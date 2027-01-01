import fcntl
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import uuid


def run(arguments):
    subprocess.run([str(argument) for argument in arguments], check=True)


def save(path, value):
    temporary = path.with_suffix(".tmp")
    temporary.write_text(json.dumps(value, indent=2) + "\n")
    temporary.replace(path)


def sync_sources(repo, workspace, module):
    excluded = module["sources"][0].get("skip", []) + [
        ".git", ".flatpak-builder", "__pycache__", "cargo-home", "corepack",
        "yarn-cache", "target", "node_modules", ".theseus", "protoc-source",
        "postgresql-cache",
    ]
    arguments = ["rsync", "--archive", "--checksum", "--delete", "--itemize-changes"]
    arguments.extend(f"--exclude={pattern}" for pattern in excluded)
    arguments.extend([str(repo) + "/", str(workspace) + "/"])
    changes = subprocess.check_output(arguments, text=True)
    if changes:
        print(changes, end="", flush=True)
    return bool(changes)


def build_command(manifest, module, workspace, app, command):
    options = module["build-options"]
    environment = {
        "PATH": "/app/bin:/usr/bin:" + manifest["build-options"]["append-path"],
        "LD_LIBRARY_PATH": "/app/lib",
        "PKG_CONFIG_PATH": "/app/lib/pkgconfig:/app/share/pkgconfig:/usr/lib/pkgconfig:/usr/share/pkgconfig",
        "FLATPAK_DEST": "/app",
        "FLATPAK_BUILDER_BUILDDIR": "/run/build/kompress",
        "FLATPAK_BUILDER_N_JOBS": str(os.cpu_count() or 1),
        **options["env"],
    }
    if "SQLX_OFFLINE_DIR" in os.environ:
        environment["SQLX_OFFLINE_DIR"] = os.environ["SQLX_OFFLINE_DIR"]
    return [
        "flatpak", "build", "--die-with-parent", "--nofilesystem=host:reset",
        f"--filesystem={workspace}",
        f"--bind-mount=/run/build/kompress={workspace}",
        "--build-dir=/run/build/kompress",
        *options.get("build-args", []),
        *(f"--env={key}={value}" for key, value in environment.items()),
        str(app), "/bin/sh", "-c", command,
    ]


def resume(workspace, state_dir, output):
    workspace = workspace.resolve(strict=True)
    for required in ("Cargo.toml", "Cargo.lock", "client-gui2/package.json",
                     "protoc-source/protoc", "protoc-source/google",
                     "postgresql-cache", "cargo-home", "target"):
        if not (workspace / required).exists():
            raise ValueError(f"Incomplete build workspace: missing {workspace / required}")
    if (workspace / "cargo-home").is_symlink() or (workspace / "target").is_symlink():
        raise ValueError("Select the original workspace, not a cache-linking retry")

    identity = hashlib.sha256(str(workspace).encode()).hexdigest()[:16]
    continuation = state_dir / "resume" / identity
    continuation.mkdir(parents=True, exist_ok=True)
    with (continuation / "lock").open("w") as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            raise ValueError(f"A continuation is already running for {workspace}")
        continue_locked(workspace, state_dir, output, continuation)


def continue_locked(workspace, state_dir, output, continuation):
    manifest_path = continuation / "manifest.json"
    progress_path = continuation / "progress.json"
    previous_manifest = json.loads(manifest_path.read_text()) if manifest_path.exists() else None
    manifest = json.loads(subprocess.check_output([
        "flatpak-builder", "--show-manifest",
        str(Path(__file__).with_name("com.kompress.client.yml")),
    ], cwd=continuation))
    module = next(item for item in manifest["modules"] if item["name"] == "kompress")
    dependencies = {**manifest, "modules": [
        item for item in manifest["modules"] if item["name"] != "kompress"
    ]}
    dependencies_path = continuation / "dependencies.json"
    save(dependencies_path, dependencies)
    progress = json.loads(progress_path.read_text()) if progress_path.exists() else {"next": 0}
    app = continuation / "app"
    repository = continuation / "repository"
    initial_metadata = continuation / "initial-metadata"
    # Invalidate checkpoints before syncing: an interrupted sync must not leave
    # successful checkpoints referring to partially updated sources.
    saved_progress = progress.copy()
    progress = {"next": 0 if not initial_metadata.exists() else min(progress["next"], 1)}
    save(progress_path, progress)
    changed = sync_sources(Path(__file__).resolve().parents[2], workspace, module)
    if previous_manifest != manifest:
        progress = {"next": 0}
    elif not changed:
        progress = saved_progress
    if progress["next"] == 1 and initial_metadata.exists():
        (app / "metadata").write_bytes(initial_metadata.read_bytes())
    save(manifest_path, manifest)
    save(progress_path, progress)
    print(f"Continuing directly in: {workspace}", flush=True)
    print(f"Staging and progress retained in: {continuation}", flush=True)

    actions = [([
        "flatpak-builder", "--user", "--build-only", "--force-clean",
        f"--state-dir={state_dir}", app, dependencies_path,
    ], "Prepare missing staging and remaining dependency modules")]
    actions.extend((build_command(manifest, module, workspace, app, command), command)
                   for command in module["build-commands"])
    actions.append((build_command(manifest, module, workspace, app,
        "rm -f /app/bin/protoc && rm -rf /app/include && "
        "strip --strip-unneeded /app/bin/kompress-server /app/bin/client-gui2"),
        "Clean and strip installed application binaries"))
    actions.append(([
        "flatpak-builder", "--user", "--finish-only", "--disable-cache", f"--state-dir={state_dir}",
        f"--repo={repository}", app, dependencies_path,
    ], "Finish and export the application"))
    for index, (arguments, description) in enumerate(actions):
        if index < progress["next"]:
            continue
        print(f"[{index + 1}/{len(actions)}] {description}", flush=True)
        if index == len(actions) - 1:
            export = app / "export"
            if export.exists():
                export.rename(continuation / f"export-before-finish-{uuid.uuid4().hex}")
            (app / "metadata").write_bytes(initial_metadata.read_bytes())
        run(arguments)
        if index == 0:
            initial_metadata.write_bytes((app / "metadata").read_bytes())
        save(progress_path, {"next": index + 1})
    with tempfile.TemporaryDirectory(dir=output.parent) as directory:
        bundle = Path(directory) / output.name
        run([
            "flatpak", "build-bundle", "--runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo",
            repository, bundle, manifest["id"], manifest.get("branch", "stable"),
        ])
        bundle.replace(output)
    print(f"Created {output}", flush=True)
    run(["flatpak", "build-update-repo", "--prune", "--prune-depth=0", repository])


if __name__ == "__main__":
    try:
        resume(*(Path(argument) for argument in sys.argv[1:]))
    except (ValueError, OSError, subprocess.CalledProcessError) as error:
        print(f"Resume failed: {error}\nExisting workspace and progress were preserved.", file=sys.stderr)
        sys.exit(1)

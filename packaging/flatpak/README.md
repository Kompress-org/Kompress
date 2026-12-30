# Combined Linux Flatpak

This packaging builds `server` with `full-embed` and `client-gui2` inside the
GNOME 50 Flatpak SDK, then exports a single x86_64 Flatpak bundle. It is an
additive alternative to the AppImage packaging; the existing AppImage build is
unchanged.

The build uses the official Flatpak Rust and Node SDK extensions. Cargo and
Yarn resolve the committed lockfiles inside the build sandbox with network
access. The PostgreSQL 17.10.0 archive, Typst 0.13.1 binary and protoc 21.12
binary are downloaded by `flatpak-builder` as checksum-pinned sources. A
compatible libxml2 ABI is included for the embedded PostgreSQL binaries.

## Build

Install `flatpak`, `flatpak-builder`, `appstreamcli`, `python3`, and `rsync` through the host package
manager, then run from the repository root:

```sh
packaging/flatpak/build.sh
```

On NixOS, all three tools can be provided without changing the system
configuration:

```sh
nix shell nixpkgs#flatpak nixpkgs#flatpak-builder nixpkgs#appstream
```

The script defaults to continuing the existing `build/kompress-9` workspace below
`${XDG_CACHE_HOME:-$HOME/.cache}/kompress-flatpak-builder`. The GNOME SDK and SDK
extensions must already be installed. If that workspace is missing, the script
fails instead of starting a fresh build. It creates:

```text
flatpak-dist/Kompress-embedded-x86_64.flatpak
```

An alternative output directory and filename may be supplied:

```sh
packaging/flatpak/build.sh /path/to/releases Kompress-0.8.50-x86_64.flatpak
```

The default command resumes `kompress-9`. To explicitly select a workspace:

```sh
KOMPRESS_FLATPAK_REUSE_BUILD="$HOME/.cache/kompress-flatpak-builder/build/kompress-9" \
  packaging/flatpak/build.sh
```

This requires `python3` and `rsync`. Each invocation syncs current repository
sources, including edits and deletions, into the selected workspace. Cargo targets,
frontend dependencies, package caches and extracted tools are preserved. Commands
run through `flatpak build` with that workspace at its original
`/run/build/kompress` path; no new `kompress` module workspace is created.
Stop any other build using the workspace before continuing.

The first continuation reconstructs missing application staging and builds any
remaining dependency modules. It reruns the application's commands against its
existing outputs because the original build did not record completed commands.
Staging, export data and successful command checkpoints are retained under the
builder state directory's `resume/` folder. After a failure, repeat the same
command to retry the failed step when sources are unchanged. Source changes restart
the application commands against the preserved outputs, so Cargo and Yarn can
reuse their existing work. Manifest changes reconstruct staging and dependency
modules while preserving the application workspace. An older continuation without
a saved initial staging metadata file also reconstructs staging on its first
source update.

## Install and run

On the destination machine, install Flatpak through the system package manager
and configure Flathub if it is not already available. Then install and run:

```sh
flatpak install ./Kompress-embedded-x86_64.flatpak
flatpak run com.kompress.client
```

The Tauri WebView starts with WebKit accelerated compositing and the DMA-BUF
renderer disabled, and Mesa software rendering requested by default.
To allow hardware rendering for a launch:

```sh
flatpak run --env=WEBKIT_DISABLE_COMPOSITING_MODE=0 \
  --env=WEBKIT_DISABLE_DMABUF_RENDERER=0 \
  --env=LIBGL_ALWAYS_SOFTWARE=0 com.kompress.client
```

The bundle records Flathub as the source of its GNOME runtime. The first
installation therefore downloads the runtime when it is not already installed.
For an offline destination, transfer the runtime through a Flatpak repository
or offline-update workflow as well as the application bundle.

Application configuration and embedded database state live in Flatpak's
per-user persistent XDG directories. Typst is included for document rendering;
no host Typst installation or `.env` file is required.

The manifest deliberately grants build-time network access for the locked
Cargo and Yarn dependency graphs. This keeps private bundle builds automatic.
A Flathub submission should replace that build permission with generated Cargo
and Yarn source manifests from `flatpak-builder-tools`.

## Document PDFs

The embedded Flatpak server cannot run the required nested Bubblewrap sandbox
in the standard Flatpak runtime. Its native text output remains available.
For PDF preview or issuance, connect the client to a Linux server with the
document runtime installed. Already issued PDFs are read from storage.

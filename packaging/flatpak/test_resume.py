import contextlib
import importlib.util
import io
import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch


spec = importlib.util.spec_from_file_location("resume", Path(__file__).with_name("resume.py"))
resume = importlib.util.module_from_spec(spec)
spec.loader.exec_module(resume)


class ResumeTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(prefix="kompress-resume-test-", dir="/tmp")
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name)
        self.workspace = self.root / "kompress-9"
        self.workspace.mkdir()
        self.continuation = self.root / "continuation"
        self.continuation.mkdir()
        self.manifest = {
            "id": "com.kompress.client", "branch": "stable",
            "build-options": {"append-path": "/usr/lib/sdk/rust-stable/bin"},
            "modules": [
                {"name": "kompress", "sources": [{"type": "dir", "path": "../.."}],
                 "build-options": {"env": {"CARGO_HOME": "/run/build/kompress/cargo-home"},
                                   "build-args": ["--share=network"]},
                 "build-commands": ["prepare", "compile", "install"]},
                {"name": "libxml2-compat"},
            ],
        }
        resume.save(self.continuation / "manifest.json", self.manifest)
        (self.continuation / "app").mkdir()
        (self.continuation / "app" / "metadata").write_text("initial metadata")
        self.manifest_mock = patch.object(resume.subprocess, "check_output",
                                          return_value=json.dumps(self.manifest)).start()
        self.sync_mock = patch.object(resume, "sync_sources", return_value=False).start()
        self.addCleanup(patch.stopall)

    def continue_build(self):
        with contextlib.redirect_stdout(io.StringIO()):
            resume.continue_locked(self.workspace, self.root / "state",
                                   self.root / "result.flatpak", self.continuation)

    def create_bundle(self, arguments):
        if arguments[:2] == ["flatpak", "build-bundle"]:
            arguments[4].write_text("new bundle")

    @patch.dict(resume.os.environ, SQLX_OFFLINE_DIR="/run/build/kompress/target/sqlx-cache")
    def test_failed_command_is_retried_in_original_workspace(self):
        first_calls = []

        def fail_compile(arguments):
            first_calls.append(arguments)
            if arguments[-1] == "compile":
                raise subprocess.CalledProcessError(1, arguments)

        with patch.object(resume, "run", side_effect=fail_compile):
            with self.assertRaises(subprocess.CalledProcessError):
                self.continue_build()
        progress = json.loads((self.continuation / "progress.json").read_text())
        self.assertEqual(progress["next"], 2)
        with patch.object(resume, "run", side_effect=self.create_bundle) as run:
            self.continue_build()
        retried = run.call_args_list[0].args[0]
        self.assertEqual(retried[-1], "compile")
        self.assertEqual(retried[:2], ["flatpak", "build"])
        self.assertIn(f"--bind-mount=/run/build/kompress={self.workspace}", retried)
        self.assertIn("--build-dir=/run/build/kompress", retried)
        self.assertIn("--env=CARGO_HOME=/run/build/kompress/cargo-home", retried)
        self.assertIn("--env=SQLX_OFFLINE_DIR=/run/build/kompress/target/sqlx-cache", retried)
        self.assertFalse(any("--build-only" in call.args[0] for call in run.call_args_list))
        dependencies = json.loads((self.continuation / "dependencies.json").read_text())
        self.assertEqual([module["name"] for module in dependencies["modules"]], ["libxml2-compat"])

    def test_completed_build_replaces_bundle_and_prunes_repository(self):
        with patch.object(resume, "run", side_effect=self.create_bundle):
            self.continue_build()
        output = self.root / "result.flatpak"
        output.write_text("previous bundle")
        with patch.object(resume, "run", side_effect=self.create_bundle) as run:
            self.continue_build()
        self.assertEqual(output.read_text(), "new bundle")
        self.assertEqual(run.call_count, 2)
        self.assertEqual(run.call_args_list[0].args[0][:2], ["flatpak", "build-bundle"])
        self.assertEqual(run.call_args.args[0], [
            "flatpak", "build-update-repo", "--prune", "--prune-depth=0", self.continuation / "repository",
        ])

    def test_failed_bundle_preserves_previous_output_and_skips_pruning(self):
        with patch.object(resume, "run", side_effect=self.create_bundle):
            self.continue_build()
        output = self.root / "result.flatpak"
        output.write_text("previous bundle")

        def fail_bundle(arguments):
            self.create_bundle(arguments)
            raise subprocess.CalledProcessError(1, arguments)

        with patch.object(resume, "run", side_effect=fail_bundle) as run:
            with self.assertRaises(subprocess.CalledProcessError):
                self.continue_build()
        self.assertEqual(output.read_text(), "previous bundle")
        self.assertEqual(run.call_count, 1)
        self.assertEqual(run.call_args.args[0][:2], ["flatpak", "build-bundle"])

    def test_finalization_retries_without_restoring_dependency_cache(self):
        resume.save(self.continuation / "progress.json", {"next": 5})
        (self.continuation / "initial-metadata").write_text("initial metadata")
        app = self.continuation / "app"
        (app / "metadata").write_text("finalized metadata")
        (app / "export").mkdir()
        (app / "export" / "previous.desktop").write_text("previous export")

        def verify_finalization(arguments):
            self.create_bundle(arguments)
            if "--finish-only" in arguments:
                self.assertFalse((app / "export").exists())
                self.assertEqual((app / "metadata").read_text(), "initial metadata")

        with patch.object(resume, "run", side_effect=verify_finalization) as run:
            self.continue_build()
        self.assertEqual(run.call_count, 3)
        finish = run.call_args_list[0].args[0]
        self.assertIn("--finish-only", finish)
        self.assertIn("--disable-cache", finish)
        self.assertEqual(finish[-2], self.continuation / "app")
        self.assertEqual(run.call_args_list[1].args[0][:2], ["flatpak", "build-bundle"])
        preserved = list(self.continuation.glob("export-before-finish-*"))
        self.assertEqual(len(preserved), 1)
        self.assertEqual((preserved[0] / "previous.desktop").read_text(), "previous export")

    def test_source_edit_restarts_application_without_rebuilding_dependencies(self):
        with patch.object(resume, "run", side_effect=self.create_bundle):
            self.continue_build()
        (self.continuation / "app" / "metadata").write_text("finalized metadata")
        self.sync_mock.return_value = True
        with patch.object(resume, "run", side_effect=self.create_bundle) as run:
            self.continue_build()
        self.assertEqual(run.call_args_list[0].args[0][-1], "prepare")
        self.assertFalse(any("--build-only" in call.args[0] for call in run.call_args_list))
        self.assertEqual((self.continuation / "app" / "metadata").read_text(), "initial metadata")

    def test_incomplete_workspace_is_rejected_before_commands(self):
        with patch.object(resume, "run") as run:
            with self.assertRaisesRegex(ValueError, "Incomplete build workspace"):
                resume.resume(self.workspace, self.root / "state", self.root / "result.flatpak")
        run.assert_not_called()


class SourceSyncTests(unittest.TestCase):
    def test_sync_updates_and_deletes_sources_but_preserves_artifacts(self):
        with tempfile.TemporaryDirectory(prefix="kompress-sync-test-", dir="/tmp") as directory:
            root = Path(directory)
            repo, workspace = root / "repo", root / "workspace"
            repo.mkdir()
            workspace.mkdir()
            (repo / "source.ts").write_text("fixed")
            (workspace / "source.ts").write_text("old")
            (workspace / "deleted.ts").write_text("removed source")
            for name in ("target", "node_modules", "cargo-home", "protoc-source"):
                (workspace / name).mkdir()
                (workspace / name / "cached").write_text("keep")
            with contextlib.redirect_stdout(io.StringIO()):
                self.assertTrue(resume.sync_sources(repo, workspace, {"sources": [{}]}))
            self.assertEqual((workspace / "source.ts").read_text(), "fixed")
            self.assertFalse((workspace / "deleted.ts").exists())
            for name in ("target", "node_modules", "cargo-home", "protoc-source"):
                self.assertEqual((workspace / name / "cached").read_text(), "keep")
            with contextlib.redirect_stdout(io.StringIO()):
                self.assertFalse(resume.sync_sources(repo, workspace, {"sources": [{}]}))


if __name__ == "__main__":
    unittest.main()

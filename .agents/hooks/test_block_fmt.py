"""Unit tests for the Antigravity .agents/hooks/block_fmt.py PreToolUse hook."""

import json
from pathlib import Path
import subprocess
import unittest


ROOT = Path(__file__).resolve().parents[2]
AGENTS_DIR = ROOT / ".agents"


def run_hook(command: str, cwd: Path = ROOT) -> dict:
    payload = {
        "cwd": str(cwd),
        "workspacePaths": [str(ROOT)],
        "toolCall": {
            "id": "test-call",
            "name": "run_command",
            "args": {"CommandLine": command},
        },
    }
    out = subprocess.check_output(
        ["python3", "./hooks/block_fmt.py"],
        cwd=str(AGENTS_DIR),
        input=json.dumps(payload),
        text=True,
    )
    return json.loads(out)


class BlockFmtHookTests(unittest.TestCase):
    def setUp(self):
        self.new_a = ROOT / "server/src/__block_fmt_hook_test_a.rs"
        self.new_b = ROOT / "server/src/__block_fmt_hook_test_b.rs"
        self.new_a.write_text("// temporary untracked test file\n")
        self.new_b.write_text("// temporary untracked test file\n")

    def tearDown(self):
        self.new_a.unlink(missing_ok=True)
        self.new_b.unlink(missing_ok=True)

    def test_allows_rustfmt_on_newly_created_files_with_skip_children(self):
        allowed = [
            "rustfmt --edition 2024 --config skip_children=true server/src/__block_fmt_hook_test_a.rs",
            "rustfmt --edition=2024 --config=skip_children=true server/src/__block_fmt_hook_test_a.rs server/src/__block_fmt_hook_test_b.rs",
            "cd server && rustfmt --edition 2024 --config skip_children=true src/__block_fmt_hook_test_a.rs",
            "git -C server diff --check",
            "rg rustfmt AGENTS.md",
        ]
        for cmd in allowed:
            with self.subTest(cmd=cmd):
                res = run_hook(cmd)
                self.assertEqual(res["decision"], "allow", f"Expected allow for {cmd!r}: {res}")

    def test_blocks_existing_files_cargo_fmt_and_other_formatters(self):
        # server/src/catalog/mod.rs exists in server HEAD.
        blocked = [
            "rustfmt --edition 2024 --config skip_children=true server/src/catalog/mod.rs",
            "rustfmt --edition 2024 --config skip_children=true server/src/__block_fmt_hook_test_a.rs server/src/catalog/mod.rs",
            "rustfmt --edition 2024 server/src/__block_fmt_hook_test_a.rs",
            "rustfmt --edition 2024 --config skip_children=true server/src/*.rs",
            "echo server/src/__block_fmt_hook_test_a.rs | xargs rustfmt --edition 2024 --config skip_children=true",
            "rustfmt --edition 2024 --config skip_children=true",
            "cargo fmt",
            "cd server && cargo fmt",
            "cargo +nightly fmt",
            "npx prettier --write src/",
            "ruff format .",
        ]
        for cmd in blocked:
            with self.subTest(cmd=cmd):
                res = run_hook(cmd)
                self.assertEqual(res["decision"], "deny", f"Expected deny for {cmd!r}: {res}")


if __name__ == "__main__":
    unittest.main()

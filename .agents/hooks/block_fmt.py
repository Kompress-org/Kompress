#!/usr/bin/env python3
"""Antigravity PreToolUse hook enforcing AGENTS.md formatting rules:

- Always block `cargo fmt` and all non-Rust auto-formatters.
- Allow `rustfmt` ONLY when:
  1. Invoked directly (not via xargs/subshell/stdin),
  2. `--config skip_children=true` is explicitly passed, AND
  3. Every target is an existing `.rs` file inside the workspace that is newly
     created (does NOT exist in git `HEAD` of its owning repository/submodule).
"""

from __future__ import annotations

import json
import os
from pathlib import Path
import re
import shlex
import subprocess
import sys

BLOCKED_BINARIES = {
    "prettier",
    "alejandra",
    "nixpkgs-fmt",
    "nixfmt",
    "black",
    "autopep8",
    "yapf",
    "stylua",
    "gofmt",
    "goimports",
    "shfmt",
    "clang-format",
    "sqlfmt",
    "pg_format",
}

WRAPPER_BINARIES = {
    "env",
    "command",
    "exec",
    "nohup",
    "nice",
    "sudo",
    "time",
    "timeout",
    "xargs",
    "npx",
    "pnpx",
    "bunx",
}

RUSTFMT_VALUE_FLAGS = {
    "--edition",
    "--config",
    "--config-path",
    "--color",
    "--emit",
    "--print-config",
}

ENV_ASSIGN_RE = re.compile(r"^[A-Za-z_][A-Za-z0-9_]*=.*$")
SEGMENT_SPLIT_RE = re.compile(r"(?:&&|\|\||[;\n|&`])")
GLOB_CHARS = set("*?[")
FALLBACK_FMT_RE = re.compile(
    r"(?:^|[^A-Za-z0-9_./-])(?:rustfmt|cargo(?:\s+\+\S+)?(?:\s+-\S+)*\s+fmt)\b"
)

DEFAULT_REASON = (
    "Formatting existing files, workspace/package `cargo fmt`, and other auto-formatters "
    "are blocked by .agents/hooks.json (per AGENTS.md). Only `rustfmt --edition <ed> "
    "--config skip_children=true <new_file.rs>` on newly created files not in git HEAD is allowed."
)


def strip_wrappers(tokens: list[str]) -> tuple[list[str], bool]:
    """Strip harmless command wrappers; return (remaining_tokens, saw_xargs)."""
    idx = 0
    saw_xargs = False
    while idx < len(tokens):
        tok = tokens[idx]
        if ENV_ASSIGN_RE.match(tok):
            idx += 1
            continue
        base = os.path.basename(tok)
        if base in WRAPPER_BINARIES:
            if base == "xargs":
                saw_xargs = True
            idx += 1
            if base == "timeout" and idx < len(tokens):
                while idx < len(tokens) and tokens[idx].startswith("-"):
                    idx += 1
                if idx < len(tokens):
                    idx += 1
            elif base == "xargs":
                while idx < len(tokens) and tokens[idx].startswith("-"):
                    flag = tokens[idx]
                    idx += 1
                    if flag in {"-I", "-n", "-P", "-L", "-d", "-E", "-s"} and idx < len(tokens):
                        idx += 1
            elif base in {"env", "nice", "sudo"}:
                while idx < len(tokens) and tokens[idx].startswith("-"):
                    idx += 1
            continue
        break
    return tokens[idx:], saw_xargs


def is_newly_created_in_git(path: Path, workspace_roots: list[Path]) -> tuple[bool, str]:
    """Return (True, '') iff `path` is a newly created `.rs` file inside workspace, absent from HEAD."""
    if path.suffix != ".rs":
        return False, f"rustfmt target is not a .rs file: {path}"

    resolved = path.resolve()
    if workspace_roots and not any(
        resolved == root or root in resolved.parents for root in workspace_roots
    ):
        return False, f"rustfmt target is outside the workspace: {resolved}"

    if not resolved.is_file():
        return False, f"rustfmt target does not exist as a regular file: {resolved}"

    top_proc = subprocess.run(
        ["git", "-C", str(resolved.parent), "rev-parse", "--show-toplevel"],
        capture_output=True,
        text=True,
        check=False,
    )
    if top_proc.returncode != 0:
        return False, f"cannot verify git tracking state for {resolved}"

    toplevel = Path(top_proc.stdout.strip()).resolve()
    try:
        rel = resolved.relative_to(toplevel).as_posix()
    except ValueError:
        return False, f"cannot compute repo-relative path for {resolved}"

    head_check = subprocess.run(
        ["git", "-C", str(toplevel), "cat-file", "-e", f"HEAD:{rel}"],
        capture_output=True,
        text=True,
        check=False,
    )
    if head_check.returncode == 0:
        return False, f"rustfmt blocked on existing tracked file (present in HEAD): {rel}"

    return True, ""


def check_rustfmt_invocation(
    rest: list[str],
    saw_xargs: bool,
    current_dir: Path,
    workspace_roots: list[Path],
) -> str | None:
    """Return a denial reason string if blocked, or None if allowed."""
    if saw_xargs:
        return "rustfmt via xargs is blocked; invoke rustfmt directly on newly created files only."

    has_skip_children = False
    files: list[str] = []

    i = 0
    end_of_flags = False
    while i < len(rest):
        arg = rest[i]
        if not end_of_flags and arg == "--":
            end_of_flags = True
            i += 1
            continue
        if not end_of_flags and arg.startswith("-"):
            if arg == "--config" and i + 1 < len(rest):
                cfg_val = rest[i + 1]
                parts = [p.strip() for p in cfg_val.split(",")]
                if "skip_children=true" in parts:
                    has_skip_children = True
                i += 2
                continue
            if arg.startswith("--config="):
                cfg_val = arg.split("=", 1)[1]
                parts = [p.strip() for p in cfg_val.split(",")]
                if "skip_children=true" in parts:
                    has_skip_children = True
                i += 1
                continue
            if arg in RUSTFMT_VALUE_FLAGS and i + 1 < len(rest):
                i += 2
                continue
            i += 1
            continue
        files.append(arg)
        i += 1

    if not has_skip_children:
        return "rustfmt requires `--config skip_children=true` so child modules are never formatted."
    if not files:
        return "rustfmt without explicit newly-created file path arguments is blocked."

    for raw in files:
        if any(ch in GLOB_CHARS for ch in raw):
            return f"rustfmt with glob pattern is blocked: {raw}"
        candidate = Path(raw)
        if not candidate.is_absolute():
            candidate = current_dir / candidate
        ok, err = is_newly_created_in_git(candidate, workspace_roots)
        if not ok:
            return err

    return None


def check_segment(
    segment: str,
    current_dir: Path,
    workspace_roots: list[Path],
) -> tuple[str | None, Path]:
    """Return (denial_reason_or_none, updated_cwd)."""
    segment = segment.strip()
    if not segment:
        return None, current_dir
    try:
        tokens = shlex.split(segment, posix=True)
    except ValueError:
        if FALLBACK_FMT_RE.search(segment):
            return DEFAULT_REASON, current_dir
        return None, current_dir

    tokens, saw_xargs = strip_wrappers(tokens)
    if not tokens:
        return None, current_dir

    base = os.path.basename(tokens[0])
    rest = tokens[1:]

    if base == "cd" and rest:
        target = Path(os.path.expanduser(rest[0]))
        next_dir = target if target.is_absolute() else (current_dir / target)
        return None, next_dir

    if base == "rustfmt":
        reason = check_rustfmt_invocation(rest, saw_xargs, current_dir, workspace_roots)
        return reason, current_dir

    if base in BLOCKED_BINARIES:
        return DEFAULT_REASON, current_dir

    if base == "cargo":
        i = 0
        while i < len(rest):
            arg = rest[i]
            if arg.startswith("+"):
                i += 1
                continue
            if arg in {"-C", "--config", "--color", "-Z"}:
                i += 2
                continue
            if arg.startswith("-"):
                i += 1
                continue
            if arg == "fmt":
                return DEFAULT_REASON, current_dir
            return None, current_dir
        return None, current_dir

    if base in {"ruff", "biome", "deno", "dprint", "taplo"}:
        if any(arg in {"fmt", "format"} for arg in rest[:3]):
            return DEFAULT_REASON, current_dir
        if base == "biome" and "check" in rest[:2] and any(
            arg in {"--write", "--apply", "--apply-unsafe"} for arg in rest
        ):
            return DEFAULT_REASON, current_dir

    if base in {"npm", "pnpm", "yarn", "bun"} and rest:
        if rest[0] in {"fmt", "format"} or (
            rest[0] == "run" and len(rest) > 1 and rest[1] in {"fmt", "format"}
        ):
            return DEFAULT_REASON, current_dir
        if rest[0] == "exec" and len(rest) > 1 and os.path.basename(rest[1]) in BLOCKED_BINARIES:
            return DEFAULT_REASON, current_dir

    if base in {"sh", "bash", "zsh", "dash", "fish"}:
        for i, arg in enumerate(rest):
            if arg in {"-c", "-lc", "-ec", "-euo"} or (arg.startswith("-") and "c" in arg[1:]):
                if i + 1 < len(rest):
                    reason = check_command(rest[i + 1], current_dir, workspace_roots)
                    if reason is not None:
                        return reason, current_dir

    return None, current_dir


def check_command(command: str, start_dir: Path, workspace_roots: list[Path]) -> str | None:
    current_dir = start_dir
    for segment in SEGMENT_SPLIT_RE.split(command):
        reason, current_dir = check_segment(segment, current_dir, workspace_roots)
        if reason is not None:
            return reason
    for match in re.finditer(r"\$\(([^)]+)\)", command):
        reason = check_command(match.group(1), start_dir, workspace_roots)
        if reason is not None:
            return reason
    return None


def main() -> None:
    try:
        payload = json.load(sys.stdin)
    except Exception:
        print(json.dumps({"decision": "allow"}))
        return

    tool_call = payload.get("toolCall") or {}
    args = tool_call.get("args") or {}
    command = (
        args.get("CommandLine")
        or args.get("commandLine")
        or args.get("command")
        or ""
    )

    hook_repo_root = Path(__file__).resolve().parents[2]
    cwd_raw = payload.get("cwd") or str(hook_repo_root)
    start_dir = Path(cwd_raw)
    ws_raw = payload.get("workspacePaths") or [str(hook_repo_root)]
    workspace_roots = [Path(p).resolve() for p in ws_raw]

    if isinstance(command, str):
        reason = check_command(command, start_dir, workspace_roots)
        if reason is not None:
            print(json.dumps({"decision": "deny", "reason": reason}))
            return

    print(json.dumps({"decision": "allow"}))


if __name__ == "__main__":
    main()

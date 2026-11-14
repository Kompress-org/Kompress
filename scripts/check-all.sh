#!/usr/bin/env bash
# Compiles the server and both clients against the current proto, so a proto
# change a client has not followed fails here instead of in front of a user.
# Run it after every change under common/proto.
set -euo pipefail
cd "$(dirname "$0")/.."

# Server, TUI client and the shared crates, tests included.
cargo check --workspace --all-targets
# The Tauri side of the GUI is not a workspace member.
cargo check --manifest-path client-gui2/src-tauri/Cargo.toml --all-targets
# The GUI's TypeScript.
(cd client-gui2 && yarn run check)

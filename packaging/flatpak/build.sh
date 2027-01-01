#!/bin/bash

set -euo pipefail

if [[ $# -gt 2 ]]; then
    echo "Usage: $0 [OUTPUT_DIRECTORY] [OUTPUT_FILENAME]" >&2
    exit 2
fi

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd -- "$script_dir/../.." && pwd)"
output_directory="${1:-$repo_root/flatpak-dist}"
output_name="${2:-Kompress-embedded-x86_64.flatpak}"

if [[ "$output_name" == */* || "$output_name" != *.flatpak ]]; then
    echo "OUTPUT_FILENAME must be a portable filename ending in .flatpak" >&2
    exit 2
fi
if [[ "$(uname -m)" != x86_64 ]]; then
    echo "The Flatpak production build currently supports x86_64 only" >&2
    exit 1
fi
for command in flatpak flatpak-builder appstreamcli python3 rsync; do
    if ! command -v "$command" >/dev/null 2>&1; then
        echo "$command is required to build the Flatpak" >&2
        exit 1
    fi
done

mkdir -p "$output_directory"
output_directory="$(cd -- "$output_directory" && pwd)"

cache_home="${XDG_CACHE_HOME:-${HOME:?HOME is not set}/.cache}"
state_dir="$cache_home/kompress-flatpak-builder"
mkdir -p "$state_dir"

reuse_build="${KOMPRESS_FLATPAK_REUSE_BUILD:-$state_dir/build/kompress-9}"
export SQLX_OFFLINE_DIR=/run/build/kompress/target/sqlx-cache
exec python3 "$script_dir/resume.py" "$reuse_build" \
    "$state_dir" "$output_directory/$output_name"

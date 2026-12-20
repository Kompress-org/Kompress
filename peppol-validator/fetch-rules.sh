#!/bin/sh
# SPDX-License-Identifier: MPL-2.0
# Provision assets separately. Neither the build script nor the executable downloads anything.
set -eu
dest=${1:?Supply a destination directory}
mkdir -p "$dest"
temp=$(mktemp -d "$dest/.fetch.XXXXXXXX")
trap 'rm -rf "$temp"' EXIT
manifest="$(dirname "$0")/../packaging/peppol-rules.json"
jq -er 'to_entries[] | [.key, .value.url, .value.sha256] | @tsv' "$manifest" > "$temp/inputs"
while read -r name url sha; do
    case "$name" in ''|*/*|.|..) exit 1 ;; esac
    curl -fsSL --proto '=https' --max-time 180 "$url" -o "$temp/$name"
    printf '%s  %s\n' "$sha" "$temp/$name" | sha256sum -c -
done < "$temp/inputs"
while read -r name url sha; do
    mv "$temp/$name" "$dest/$name"
done < "$temp/inputs"

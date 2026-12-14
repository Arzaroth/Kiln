#!/usr/bin/env bash
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
base=$HOME/.local/share/kiln
bin=$HOME/.local/bin/kiln
entry=$base/core/kiln/cli.py
if [[ -e $bin || -L $bin ]]; then
    [[ $(readlink "$bin") == "$entry" ]] || { echo "Existing kiln command is managed separately" >&2; exit 1; }
fi
if [[ -e $base/core && ! -f $base/core/.kiln-install ]]; then
    echo "Existing core is managed separately" >&2
    exit 1
fi
mkdir -p "$base" "$(dirname "$bin")"
stage=$(mktemp -d "$base/.install.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
mkdir -p "$stage/core/kiln"
cp "$root/manifest.json" "$stage/core/"
cp -R "$root"/kiln/{*.py,templates} "$stage/core/kiln/"
touch "$stage/core/.kiln-install"
"$stage/core/kiln/cli.py" --help >/dev/null
if [[ -d $base/core ]]; then
    mv "$base/core" "$stage/previous"
fi
if ! mv -T "$stage/core" "$base/core"; then
    if [[ -d $stage/previous ]]; then mv "$stage/previous" "$base/core"; fi
    exit 1
fi
if [[ ! -L $bin ]]; then ln -s "$entry" "$bin"; fi
echo "Installed $bin"

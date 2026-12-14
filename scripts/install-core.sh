#!/usr/bin/env bash
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
base=$HOME/.local/share/kiln
bin=$HOME/.local/bin/kiln
if [[ -L $bin ]]; then
    [[ $(readlink "$bin") == "$base/core/kiln/cli.py" && -f $base/core/.kiln-install ]] || {
        echo "Existing kiln link is managed separately" >&2
        exit 1
    }
elif [[ -e $bin && ( ! -f $bin || ! -f $base/.kiln-install ) ]]; then
    echo "Existing kiln command is managed separately" >&2
    exit 1
fi
source_bin=$("$root/scripts/build.sh")
mkdir -p "$base" "$(dirname "$bin")"
stage=$(mktemp "$HOME/.local/bin/.kiln.XXXXXXXX")
trap 'rm -f "$stage"' EXIT
install -m755 "$source_bin" "$stage"
[[ $("$stage" --version) == "Kiln $(jq -er .version "$root/manifest.json")" ]] || {
    echo "Kiln binary version mismatch" >&2
    exit 1
}
touch "$base/.kiln-install"
mv -Tf "$stage" "$bin"
echo "Installed $bin"

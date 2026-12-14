#!/usr/bin/env bash
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
base=$HOME/.local/share/kiln
bin=$HOME/.local/bin/kiln
marker=$base/.kiln-install
mkdir -p "$base" "$(dirname "$bin")"
lock=$HOME/.local/bin/.kiln-update.lock
if [[ ! /proc/self/fd/9 -ef $lock ]]; then exec 9>>"$lock"; fi
flock -n 9 || { echo "Another Kiln installation is running" >&2; exit 1; }
verify_legacy=false
if [[ -L $bin ]]; then
    [[ $(readlink "$bin") == "$base/core/kiln/cli.py" && -f $base/core/.kiln-install ]] || {
        echo "Existing kiln link is managed separately" >&2
        exit 1
    }
elif [[ -e $bin ]]; then
    if [[ -f $bin && -f $marker && ! -L $marker && ! -s $marker ]]; then
        verify_legacy=true
    elif [[ ! -f $bin || ! -f $marker || -L $marker || $(<"$marker") != "$(sha256sum < "$bin" | cut -d' ' -f1)" ]]; then
        echo "Existing kiln command is managed separately" >&2
        exit 1
    fi
fi
source_bin=$("$root/scripts/build.sh")
stage=$(mktemp "$HOME/.local/bin/.kiln.XXXXXXXX")
state=$(mktemp -d "$base/.install.XXXXXXXX")
trap 'rm -f "$stage"; rm -rf "$state"' EXIT
install -m755 "$source_bin" "$stage"
[[ $("$stage" --version) == "Kiln $(jq -er .version "$root/manifest.json")" ]] || {
    echo "Kiln binary version mismatch" >&2
    exit 1
}
if $verify_legacy && ! cmp -s "$bin" "$stage"; then
    echo "Unverified Kiln installation. Update with kiln --update before reinstalling." >&2
    exit 1
fi
sha256sum < "$stage" | cut -d' ' -f1 > "$state/digest"
if [[ -f $marker ]]; then cp -a "$marker" "$state/previous"; fi
mv -Tf "$state/digest" "$marker"
if ! mv -Tf "$stage" "$bin"; then
    if [[ -f $state/previous ]]; then mv -Tf "$state/previous" "$marker"; else rm -f "$marker"; fi
    exit 1
fi
echo "Installed $bin"

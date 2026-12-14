#!/usr/bin/env bash
set -euo pipefail

id=arzaroth.local-models
plugins=${XDG_CONFIG_HOME:-$HOME/.config}/omarchy/plugins
target=$plugins/$id
installed=false
marker=$HOME/.local/share/kiln/.kiln-install
self=${BASH_SOURCE[0]:-}
source_dir=""
if [[ -n $self ]]; then
    source_dir=$(cd "$(dirname "$self")/.." && pwd)
fi

fail() { echo "$*" >&2; exit 1; }

download() {
    local tag=$1
    local url=${KILN_DOWNLOAD_URL:-https://github.com/Arzaroth/Kiln/releases/download}
    if [[ -z $tag ]]; then
        tag=$(curl -fsSL "${KILN_API_URL:-https://api.github.com/repos/Arzaroth/Kiln}/releases/latest" | jq -er .tag_name)
    fi
    [[ $tag =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "Invalid release tag"
    local name
    name=kiln-$tag-linux-$(uname -m)
    curl -fsSL "$url/$tag/$name.tar.gz" -o "$work/$name.tar.gz"
    curl -fsSL "$url/$tag/SHA256SUMS" -o "$work/SHA256SUMS"
    (cd "$work" && sha256sum "$name.tar.gz" | grep -Fxqf - SHA256SUMS) || fail "Release checksum mismatch"
    tar -xzf "$work/$name.tar.gz" -C "$work"
    source_dir=$work/$name
    [[ $(jq -er .version "$source_dir/manifest.json") == "${tag#v}" ]] || fail "Version mismatch"
}

cleanup() {
    local status=$?
    if [[ $status != 0 && $installed == true ]]; then
        if [[ -f $work/marker ]]; then mv -Tf "$work/marker" "$marker"; else rm -f "$marker"; fi
        local bin=$HOME/.local/bin/kiln
        if [[ -e $work/bin || -L $work/bin ]]; then
            mv -Tf "$work/bin" "$bin"
        else
            rm -f "$bin"
        fi
        if [[ ! -d $work/old && -f $target/.kiln-install ]]; then mv -T "$target" "$work/failed"; fi
    fi
    if [[ $status != 0 && -d $work/old ]]; then
        if [[ -f $target/.kiln-install ]]; then
            mv -T "$target" "$work/failed"
        fi
        mv -T "$work/old" "$target" || { echo "Backup kept in $work" >&2; return 1; }
    fi
    if [[ $status != 0 && $installed == true ]]; then
        omarchy-shell shell rescanPlugins >/dev/null || true
    fi
    rm -rf "$work"
}

check_target() {
    [[ ! -L $target && ! -e $target/.git && -f $target/.kiln-install ]] || fail "Existing plugin is managed separately"
}

install_plugin() {
    "$source_dir/scripts/stage-widget.sh" "$work/new"
    omarchy-plugin-validate "$work/new"
    [[ $(jq -er .id "$work/new/manifest.json") == "$id" ]] || fail "Wrong plugin"
    if [[ -e $target || -L $target ]]; then
        check_target
        mv "$target" "$work/old"
    fi
    local bin=$HOME/.local/bin/kiln
    if [[ -f $bin || -L $bin ]]; then cp -a "$bin" "$work/bin"; fi
    if [[ -f $marker ]]; then cp -a "$marker" "$work/marker"; fi
    "$source_dir/scripts/install-core.sh"
    installed=true
    mv -T "$work/new" "$target"
    omarchy-shell shell rescanPlugins >/dev/null
    for ((attempt=0; attempt<40; attempt++)); do
        if omarchy-plugin-list --json | jq -e --arg id "$id" 'any(.[]; .id == $id)' >/dev/null; then
            omarchy-plugin-enable "$id"
            return
        fi
        sleep 0.05
    done
    fail "Omarchy did not discover Kiln"
}

main() {
    if [[ ${1:-} != --version && $# -gt 1 ]]; then fail "Unexpected arguments"; fi
    mkdir -p "$HOME/.local/bin"
    exec 9>>"$HOME/.local/bin/.kiln-update.lock"
    flock -n 9 || fail "Another Kiln installation is running"
    case "${1:-}" in
        --uninstall) check_target; omarchy-plugin-remove "$id" --yes; return ;;
        --help|-h) echo "install.sh [--release | --version X.Y.Z | --uninstall]"; return ;;
        --release) source_dir="" ;;
        --version) [[ $# == 2 ]] || fail "Expected X.Y.Z"; source_dir="" ;;
        "") ;;
        *) fail "Unknown option: $1" ;;
    esac
    mkdir -p "$plugins"
    work=$(mktemp -d "$plugins/.kiln.XXXXXXXX")
    trap cleanup EXIT
    if [[ -z $source_dir ]]; then
        local v=${2:-}
        download "${v:+v${v#v}}"
    fi
    install_plugin
}

main "$@"

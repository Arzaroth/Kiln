#!/usr/bin/env bash
set -euo pipefail

id=arzaroth.local-models
plugins=$HOME/.config/omarchy/plugins
target=$plugins/$id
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
    local name=kiln-${tag#v}
    curl -fsSL "$url/$tag/$name.tar.gz" -o "$work/$name.tar.gz"
    curl -fsSL "$url/$tag/SHA256SUMS" -o "$work/SHA256SUMS"
    (cd "$work" && sha256sum "$name.tar.gz" | grep -Fxqf - SHA256SUMS) || fail "Release checksum mismatch"
    tar -xzf "$work/$name.tar.gz" -C "$work"
    source_dir=$work/$name
    [[ $(jq -er .version "$source_dir/manifest.json") == "${tag#v}" ]] || fail "Version mismatch"
}

cleanup() {
    local status=$?
    if [[ $status != 0 && -d $work/old ]]; then
        if [[ -f $target/.kiln-install ]]; then
            mv -T "$target" "$work/failed"
        fi
        mv -T "$work/old" "$target" || { echo "Backup kept in $work" >&2; return 1; }
        omarchy-shell shell rescanPlugins >/dev/null || true
    fi
    rm -rf "$work"
}

check_target() {
    [[ ! -L $target && ! -e $target/.git && -f $target/.kiln-install ]] || fail "Existing plugin is managed separately"
}

install_plugin() {
    local digest ui
    mkdir -p "$work/new/ui"
    cp -R "$source_dir"/{manifest.json,qmldir,*.qml,*.js,i18n} "$work/new/ui/"
    digest=$(cd "$work/new/ui" && export LC_ALL=C && sha256sum -- manifest.json qmldir *.qml *.js i18n/*.json | sha256sum)
    ui=ui-${digest:0:16}
    mv "$work/new/ui" "$work/new/$ui"
    cp "$source_dir/LICENSE" "$work/new/"
    jq --arg ui "$ui" '.entryPoints.barWidget = ($ui + "/" + .entryPoints.barWidget)' \
        "$work/new/$ui/manifest.json" > "$work/new/manifest.json"
    omarchy-plugin-validate "$work/new"
    [[ $(jq -er .id "$work/new/manifest.json") == "$id" ]] || fail "Wrong plugin"
    if [[ -e $target || -L $target ]]; then
        check_target
        mv "$target" "$work/old"
    fi
    touch "$work/new/.kiln-install"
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
    "$source_dir/scripts/install-core.sh"
    install_plugin
}

main "$@"

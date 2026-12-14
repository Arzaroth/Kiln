#!/usr/bin/env bash
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
out=${1:-"$root/dist"}
version=$(jq -er .version "$root/manifest.json")
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || exit 1
name=kiln-$version
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/$name/kiln" "$work/$name/scripts" "$out"
cp -R "$root"/{manifest.json,qmldir,*.qml,*.js,i18n,LICENSE,README.md} "$work/$name/"
cp -R "$root"/kiln/{*.py,templates} "$work/$name/kiln/"
cp "$root"/scripts/install{,-core}.sh "$work/$name/scripts/"
epoch=${SOURCE_DATE_EPOCH:-$(git -C "$root" log -1 --format=%ct)}
tar --sort=name --mtime="@$epoch" --numeric-owner --owner=0 --group=0 --mode='u+rwX,go+rX,go-w' \
    -C "$work" -cf - "$name" | gzip -n > "$out/$name.tar.gz"
(cd "$out" && sha256sum "$name.tar.gz" > SHA256SUMS)
echo "$out/$name.tar.gz"

#!/usr/bin/env bash
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
out=${1:-"$root/dist"}
version=$(jq -er .version "$root/manifest.json")
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ && $(uname -s) == Linux ]] || exit 1
arch=$(uname -m)
[[ $arch == x86_64 || $arch == aarch64 ]] || exit 1
name=kiln-v$version-linux-$arch
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/$name/scripts" "$out"
binary=$("$root/scripts/build.sh")
[[ $("$binary" --version) == "Kiln $version" ]] || exit 1
install -m755 "$binary" "$work/$name/kiln"
for id in arzaroth.kiln arzaroth.local-models; do
    "$root/scripts/stage-widget.sh" "$work/$name/frontends/omarchy/$id" "$id"
done
widgets=$work/$name/frontends/omarchy
cp -R "$widgets/arzaroth.kiln" "$widgets/arzaroth.local-models/.kiln-next"
cp "$root/scripts/install.sh" "$widgets/arzaroth.local-models/.kiln-migrate.sh"
cp "$root"/{manifest.json,LICENSE,README.md} "$work/$name/"
cp "$root"/scripts/{build,stage-widget,install,install-core}.sh "$work/$name/scripts/"
epoch=${SOURCE_DATE_EPOCH:-$(git -C "$root" log -1 --format=%ct)}
tar --sort=name --mtime="@$epoch" --numeric-owner --owner=0 --group=0 --mode='u+rwX,go+rX,go-w' \
    -C "$work" -cf - "$name" | gzip -n > "$out/$name.tar.gz"
(cd "$out" && sha256sum "$name.tar.gz" > SHA256SUMS)
echo "$out/$name.tar.gz"

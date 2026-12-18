#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
out=$1
id=${2:-arzaroth.kiln}
[[ $id == arzaroth.kiln || $id == arzaroth.local-models ]]
payload=frontends/omarchy/$id
mkdir -p "$out"
if [[ -d $payload ]]; then
    cp -R "$payload/." "$out/"
    exit
fi
mkdir "$out/ui"
cp -R manifest.json qmldir ./*.qml ./*.js i18n "$out/ui/"
if [[ $id == arzaroth.local-models ]]; then
    jq --arg id "$id" '.id = $id' manifest.json > "$out/ui/manifest.json"
    sed -i 's/moduleName: "arzaroth\.kiln"/moduleName: "arzaroth.local-models"/' "$out/ui/Widget.qml"
fi
digest=$(cd "$out/ui" && export LC_ALL=C && sha256sum -- manifest.json qmldir ./*.qml ./*.js i18n/*.json | sha256sum)
ui=ui-${digest:0:16}
mv "$out/ui" "$out/$ui"
cp LICENSE "$out/"
jq --arg ui "$ui" '.entryPoints.barWidget = ($ui + "/" + .entryPoints.barWidget)' \
    "$out/$ui/manifest.json" > "$out/manifest.json"
touch "$out/.kiln-install"

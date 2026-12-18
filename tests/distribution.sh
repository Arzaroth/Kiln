#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
temp=$(mktemp -d)
trap 'rm -rf "$temp"' EXIT
if [[ -z ${KILN_BIN:-} ]]; then
    KILN_BIN=$(scripts/build.sh)
    export KILN_BIN
fi
export HOME=$temp/home PATH=$temp/bin:$PATH
export XDG_CONFIG_HOME=$HOME/.config XDG_CACHE_HOME=$HOME/.cache
export KILN_API_URL=file://$temp KILN_DOWNLOAD_URL=file://$temp/releases
id=arzaroth.kiln
target=$HOME/.config/omarchy/plugins/$id
legacy=${target%/*}/arzaroth.local-models
version=$(jq -er .version manifest.json)
tag=v$version
name=kiln-$tag-linux-$(uname -m)
release=$temp/releases/$tag
mkdir -p "$HOME" "$temp/bin"
echo '{"bar":{"layout":{"right":[]}}}' > "$HOME/layout"

cat > "$temp/bin/mock" <<'MOCK'
#!/usr/bin/env bash
set -eu
case "${0##*/}" in
    omarchy-plugin-validate) test -f "$1/$(jq -er .entryPoints.barWidget "$1/manifest.json")" ;;
    omarchy-shell)
        case "$*" in
            "shell rescanPlugins")
                [[ ! -f $HOME/no-scan ]] || exit 1
                if [[ -f $HOME/drop-once ]]; then
                    rm "$HOME/drop-once"
                    jq 'del(.bar.layout.left[1])' "$HOME/layout" > "$HOME/changed"
                    mv "$HOME/changed" "$HOME/layout"
                fi
                if [[ -f $HOME/removed-after-verify ]]; then
                    jq 'del(.bar.layout.left[1])' "$HOME/layout" > "$HOME/changed"
                    mv "$HOME/changed" "$HOME/layout"
                fi
                if [[ -f $HOME/rewrite && -f $HOME/drifted ]]; then
                    jq '.bar.layout.right[0].size = 30' "$HOME/layout" > "$HOME/changed"
                    mv "$HOME/changed" "$HOME/layout"
                fi
                echo scan >> "$HOME/scans" ;;
            "shell listShellConfig")
                [[ ! -f $HOME/no-query ]] || exit 1
                if [[ -f $HOME/edit-on-second-read ]]; then
                    if [[ -s $HOME/edit-on-second-read ]]; then
                        jq '.bar.layout.left[0].size = 9' "$HOME/layout" > "$HOME/changed"
                        mv "$HOME/changed" "$HOME/layout"
                        rm "$HOME/edit-on-second-read"
                    else
                        echo ready > "$HOME/edit-on-second-read"
                    fi
                fi
                if [[ -f $HOME/skip-twice ]]; then rm "$HOME/skip-twice"; exit 1; fi
                if [[ -f $HOME/skip-once ]]; then rm "$HOME/skip-once"; exit 1; fi
                cat "$HOME/layout" ;;
            *) exit 1 ;;
        esac ;;
    omarchy-bar)
        if [[ $1 == put ]]; then
            [[ $3 == --section && $5 == --index ]]
            if [[ -f $HOME/refuse-put && $2 == arzaroth.kiln ]]; then exit 1; fi
            jq -e --arg id "$2" --arg section "$4" --argjson index "$6" '
                if env.CHANGE_NEIGHBOR == "put" then .bar.layout.left[0].size = 9 else . end
                | .bar.layout[$section] |= (.[:$index] + [{id:$id}] + .[$index:])' "$HOME/layout" > "$HOME/changed"
            mv "$HOME/changed" "$HOME/layout"
            exit 0
        fi
        if [[ $1 == set && ${5:-} == --json ]]; then
            jq -e --arg id "$2" --arg key "$3" --argjson value "$4" '
                (.bar.layout[][] | select(type == "object" and .id == $id))[$key] = $value' "$HOME/layout" > "$HOME/changed"
            mv "$HOME/changed" "$HOME/layout"
            exit 0
        fi
        [[ $1 == set && $3 == id && ! -f $HOME/refuse ]] || exit 1
        if [[ -f $HOME/no-restore && $2 == arzaroth.kiln ]]; then exit 0; fi
        jq -e --arg old "$2" --arg id "$4" '
            if env.CHANGE_NEIGHBOR == "migrate" then .bar.layout.left[0].size = 9 else . end |
            .bar.layout[][] |= (
                if . == $old then error("widget entry must be an object")
                elif type == "object" and .id == $old then .id = $id
                else . end)' "$HOME/layout" > "$HOME/changed"
        mv "$HOME/changed" "$HOME/layout"
        if [[ $4 == arzaroth.kiln && -f $HOME/drift ]]; then
            jq '.bar.layout |= {right: [.left[1] | .size = 20], left: [.left[0]]}' "$HOME/layout" > "$HOME/changed"
            mv "$HOME/changed" "$HOME/layout"
            touch "$HOME/drifted"
        fi
        if [[ $4 == arzaroth.kiln && -f $HOME/compete ]]; then
            plugins=$HOME/.config/omarchy/plugins
            if [[ $(<"$HOME/compete") == removed ]]; then
                mv "$plugins/$4" "$HOME/unpublished"
                touch "$HOME/removed-after-verify"
            elif [[ $(<"$HOME/compete") == symlink ]]; then
                mv "$plugins/$4" "$HOME/moved"
                ln -s "$HOME/moved" "$plugins/$4"
            else
                mkdir "$plugins/$2"
                touch "$plugins/$2/unrelated"
            fi
        fi
        if [[ -f $HOME/lost ]]; then
            jq 'del(.bar.layout.left[1])' "$HOME/layout" > "$HOME/changed"
            mv "$HOME/changed" "$HOME/layout"
            if [[ -f $HOME/clear ]]; then echo '{"bar":{"layout":{"left":[]}}}' > "$HOME/layout"; fi
            exit 1
        fi
        if [[ -f $HOME/late ]]; then rm "$HOME/late"; exit 1; fi ;;
    omarchy-plugin-list) [[ $# == 1 && $1 == --json && ! -f $HOME/hidden ]] || exit 1; jq -s '.' "$HOME"/.config/omarchy/plugins/*/manifest.json ;;
    omarchy-plugin-enable)
        [[ -f $HOME/.config/omarchy/plugins/$1/.kiln-install && ! -f $HOME/refuse ]] || exit 1
        if [[ -f $HOME/retry-enable ]]; then
            echo "$1" >> "$HOME/enables"
            touch "$HOME/skip-once"
            if [[ -s $HOME/retry-enable ]]; then touch "$HOME/skip-twice"; fi
        fi
        case ${GIT_ON_ENABLE:-} in
            directory) mkdir "$HOME/.config/omarchy/plugins/$1/.git" ;;
            symlink) ln -s "$HOME/missing" "$HOME/.config/omarchy/plugins/$1/.git" ;;
        esac
        [[ $2 == --section && $3 == right && $4 == --index ]]
        jq --arg id "$1" --argjson index "$5" '
            if env.CHANGE_NEIGHBOR == "enable" then .bar.layout.left[0].size = 9 else . end
            | .bar.layout.right |= (.[:$index] + [{id:$id}] + .[$index:])
            | if env.MOVE_ADDITION == "yes" then .bar.layout.right |= reverse else . end' "$HOME/layout" > "$HOME/changed"
        mv "$HOME/changed" "$HOME/layout"
        if [[ -f $HOME/enable-race ]]; then
            mkdir "$HOME/.config/omarchy/plugins/arzaroth.local-models"
            touch "$HOME/drifted"
        fi
        if [[ -f $HOME/swap-enable ]]; then
            plugin="$HOME/.config/omarchy/plugins/$1"
            mv "$plugin" "$HOME/enabled-original"
            mkdir "$plugin"
            touch "$plugin/replacement"
        fi
        if [[ -f $HOME/plain-error ]]; then exit 1; fi
        if [[ -f $HOME/late ]]; then
            jq '.bar.layout.right[0].size = 19' "$HOME/layout" > "$HOME/changed"
            mv "$HOME/changed" "$HOME/layout"
            rm "$HOME/late"
            exit 1
        fi ;;
    omarchy-plugin-disable)
        [[ ! -f $HOME/refuse-disable ]] || exit 1
        jq --arg id "$1" '
            if env.CHANGE_NEIGHBOR == "disable" then .bar.layout.left[0].size = 9 else . end
            | del(.bar.layout[][] | select((if type == "object" then .id else . end) == $id))' "$HOME/layout" > "$HOME/changed"
        mv "$HOME/changed" "$HOME/layout"
        echo "$1" > "$HOME/removed"
        if [[ -f $HOME/reinstall ]]; then
            mkdir "$HOME/.config/omarchy/plugins/$1"
            touch "$HOME/.config/omarchy/plugins/$1/replacement"
        fi
        if [[ -f $HOME/unreadable ]]; then touch "$HOME/no-query"; fi
        if [[ -f $HOME/transient ]]; then touch "$HOME/skip-once"; fi
        [[ ! -f $HOME/disable-error ]] || exit 1 ;;
esac
MOCK
chmod +x "$temp/bin/mock"
for cmd in omarchy-shell omarchy-bar omarchy-plugin-{enable,disable,validate,list}; do
    ln -s mock "$temp/bin/$cmd"
done

reject() {
    if scripts/install.sh "$@" > "$temp/rejected" 2>&1; then
        echo "Unexpected success: $*" >&2
        exit 1
    fi
}

cat > "$temp/bin/cargo" <<'MOCK'
#!/usr/bin/env bash
echo '{"reason":"build-finished"}'
echo '{"reason":"compiler-artifact","target":{"name":"kiln"},"executable":"/other/target/kiln"}'
MOCK
chmod +x "$temp/bin/cargo"
[[ $(KILN_BIN="" scripts/build.sh) == /other/target/kiln ]]
scripts/package.sh "$release"
scripts/package.sh "$temp/second"
cmp "$release/SHA256SUMS" "$temp/second/SHA256SUMS"
printf '{"tag_name":"%s"}\n' "$tag" > "$temp/releases/latest"
scripts/install.sh --help
reject --version
reject --version ../bad
reject --bogus
reject --release extra
KILN_BIN=/usr/bin/true reject
touch "$HOME/refuse"
reject
[[ ! -e $target && ! -e $HOME/.local/bin/kiln ]]
[[ $(wc -l < "$HOME/scans") == 2 ]]
rm "$HOME/refuse"
for kind in directory symlink; do
    touch "$HOME/plain-error"
    GIT_ON_ENABLE=$kind reject
    grep -q "failed while enabling Kiln" "$temp/rejected"
    [[ -f $target/.kiln-install && ! -e $HOME/removed ]]
    if [[ $kind == directory ]]; then [[ -d $target/.git ]]; else [[ -L $target/.git ]]; fi
    mv "$target" "$temp/checkout-$kind"
    echo '{"bar":{"layout":{"right":[]}}}' > "$HOME/layout"
done
reject
grep -q "failed while enabling Kiln" "$temp/rejected"
[[ $(<"$HOME/removed") == arzaroth.kiln && ! -e $target ]]
jq -e '.bar.layout.right == []' "$HOME/layout"
rm "$HOME/removed"
echo '{"bar":{"layout":{"left":[{"id":"other","size":3}],"right":[]}}}' > "$HOME/layout"
CHANGE_NEIGHBOR=enable reject
grep -q 'Could not restore the Kiln bar entry' "$temp/rejected"
backup=$(sed -n 's/^Backup kept in //p' "$temp/rejected")
[[ -f $backup/bar.json && ! -e $HOME/removed ]]
jq -e '.bar.layout == {left:[{id:"other",size:9}],right:[{id:"arzaroth.kiln"}]}' "$HOME/layout"
rm "$HOME/plain-error"
echo '{"bar":{"layout":{"left":[{"id":"other","size":3}],"right":[]}}}' > "$HOME/layout"
CHANGE_NEIGHBOR=enable reject
grep -q 'Other Omarchy bar entries changed' "$temp/rejected"
[[ ! -e $target && ! -e $HOME/removed ]]
jq -e '.bar.layout == {left:[{id:"other",size:9}],right:[{id:"arzaroth.kiln"}]}' "$HOME/layout"
echo '{"bar":{"layout":{"right":[]}}}' > "$HOME/layout"
touch "$HOME/swap-enable"
reject
grep -q 'Plugin directory changed' "$temp/rejected"
backup=$(sed -n 's/^Backup kept in //p' "$temp/rejected")
[[ -f $target/replacement && ! -e $HOME/removed && -f $backup/bar.json ]]
jq -e '.bar.layout.right == [{id:"arzaroth.kiln"}]' "$HOME/layout"
mv "$target" "$temp/enable-replacement"
rm "$HOME/swap-enable"
echo '{"bar":{"layout":{"right":[]}}}' > "$HOME/layout"
touch "$HOME/late"
reject
[[ ! -e $target && ! -f $HOME/late ]]
grep -q "Could not restore the Kiln bar entry" "$temp/rejected"
jq -e '.bar.layout.right == [{"id":"arzaroth.kiln","size":19}]' "$HOME/layout"
echo '{"bar":{"layout":{"right":[]}}}' > "$HOME/layout"
touch "$HOME/enable-race" "$HOME/rewrite"
reject
grep -q "Another Kiln plugin appeared" "$temp/rejected"
grep -q "Plugin paths changed during rollback" "$temp/rejected"
backup=$(sed -n 's/^Backup kept in //p' "$temp/rejected")
jq -e '. == {}' "$backup/bar.json"
jq -e '.bar.layout.right == [{"id":"arzaroth.kiln"}]' "$HOME/layout"
rm "$HOME/enable-race" "$HOME/rewrite" "$HOME/drifted"
rmdir "$legacy"
echo '{"bar":{"layout":{"left":["other",{"id":"arzaroth.local-models","size":12}]}}}' > "$HOME/layout"
cp "$HOME/layout" "$temp/stale"
touch "$HOME/late"
reject
[[ ! -e $target && ! -e $legacy && ! -f $HOME/late ]]
jq -e --slurpfile before "$temp/stale" '. == $before[0]' "$HOME/layout"
echo '{"bar":{"layout":{"right":[]}}}' > "$HOME/layout"
(
    exec 8>>"$HOME/.local/bin/.kiln-update.lock"
    flock -n 8
    reject
    grep -q "installation is running" "$temp/rejected"
    if scripts/install-core.sh 2>"$temp/locked"; then exit 1; fi
    grep -q "installation is running" "$temp/locked"
)
mkdir -p "$HOME/.local/bin"
touch "$HOME/.local/bin/kiln"
reject
rm "$HOME/.local/bin/kiln"
mkdir -p "$HOME/.local/share/kiln/core/kiln"
ln -s "$HOME/.local/share/kiln/core/kiln/cli.py" "$HOME/.local/bin/kiln"
reject
touch "$HOME/.local/share/kiln/core/.kiln-install" "$HOME/refuse"
reject
[[ $(readlink "$HOME/.local/bin/kiln") == "$HOME/.local/share/kiln/core/kiln/cli.py" ]]
[[ -f $HOME/.local/share/kiln/core/.kiln-install && ! -e $HOME/.local/share/kiln/.kiln-install ]]
rm "$HOME/refuse"
mkdir -p "$target"
reject
reject --uninstall
rmdir "$target"
ln -s "$temp/not-installed" "$legacy"
reject
[[ -L $legacy && ! -e $target ]]
rm "$legacy"
mkdir -p "$legacy/.git"
touch "$legacy/.kiln-install"
reject
[[ -d $legacy/.git && ! -e $target ]]
rmdir "$legacy/.git"
ln -s "$temp/not-installed" "$legacy/.git"
reject
reject --uninstall
rm "$legacy/.git"
mkdir "$target"
reject
grep -q "managed separately" "$temp/rejected"
touch "$target/.kiln-install"
reject
grep -q "Both Kiln plugin directories" "$temp/rejected"
rm "$target/.kiln-install"
rmdir "$target"
echo '{"bar":{"layout":{"left":[{"id":"other"},{"id":"arzaroth.local-models","size":12}]}}}' > "$HOME/layout"
touch "$legacy/previous" "$HOME/refuse"
reject
[[ -f $legacy/previous && ! -e $target && -L $HOME/.local/bin/kiln ]]
rm "$HOME/refuse"
cp "$HOME/layout" "$temp/legacy-layout"
CHANGE_NEIGHBOR=migrate reject
grep -q 'Other Omarchy bar entries changed' "$temp/rejected"
if grep -q 'Could not restore the Kiln bar entry' "$temp/rejected"; then exit 1; fi
[[ -f $legacy/previous && ! -e $target ]]
jq -e '.bar.layout.left == [{id:"other",size:9},{id:"arzaroth.local-models",size:12}]' "$HOME/layout"
for action in install uninstall; do
    cp "$temp/legacy-layout" "$HOME/layout"
    touch "$HOME/edit-on-second-read" "$HOME/late"
    rm -f "$HOME/removed"
    if [[ $action == install ]]; then reject; else reject --uninstall; fi
    grep -q "Kiln bar entry changed" "$temp/rejected"
    [[ -f $legacy/previous && ! -e $target && ! -e $HOME/removed && -f $HOME/late ]]
    jq -e '.bar.layout.left == [{id:"other",size:9},{id:"arzaroth.local-models",size:12}]' "$HOME/layout"
    rm "$HOME/late"
done
cp "$temp/legacy-layout" "$HOME/layout"
touch "$HOME/drop-once"
reject
grep -q "Kiln bar entry changed before activation" "$temp/rejected"
[[ ! -e $target && -f $legacy/previous && ! -e $HOME/drop-once ]]
jq -e --slurpfile before "$temp/legacy-layout" '. == $before[0]' "$HOME/layout"
echo '{"bar":{"layout":{"right":["before","arzaroth.local-models",{"id":"after"}]}}}' > "$HOME/layout"
cp "$HOME/layout" "$temp/string-layout"
touch "$HOME/refuse-put"
mv "$legacy" "$target"
for path in "$target" "$temp/absent"; do
    reject
    grep -q "Cannot restore the bare" "$temp/rejected"
    cmp "$temp/string-layout" "$HOME/layout"
    [[ -f $path/previous && ! -e $legacy && ! -e $HOME/removed ]]
    if [[ $path == "$target" ]]; then mv "$target" "$temp/absent"; fi
done
mv "$temp/absent" "$legacy"
reject
jq -e '.bar.layout.right == ["before",{id:"arzaroth.local-models"},{id:"after"}]' "$HOME/layout"
[[ -f $legacy/previous && ! -e $target && -L $HOME/.local/bin/kiln ]]
rm "$HOME/refuse-put"
cp "$temp/legacy-layout" "$HOME/layout"
touch "$HOME/lost"
reject
[[ -f $legacy/previous && ! -e $target ]]
jq -e --slurpfile before "$temp/legacy-layout" '. == $before[0]' "$HOME/layout"
if grep -q "Could not restore" "$temp/rejected"; then exit 1; fi
touch "$HOME/clear"
reject
grep -q "Could not restore the Kiln bar entry" "$temp/rejected"
jq -e '.bar.layout.left == []' "$HOME/layout"
rm "$HOME/lost" "$HOME/clear"
cp "$temp/legacy-layout" "$HOME/layout"
touch "$HOME/drift"
reject
grep -q "changed the Kiln bar placement or settings" "$temp/rejected"
grep -q "Could not restore the Kiln bar entry" "$temp/rejected"
jq -e '.bar.layout == {left:[{"id":"other"}], right:[{"id":"arzaroth.kiln","size":20}]}' "$HOME/layout"
rm "$HOME/drifted"
touch "$HOME/late"
cp "$temp/legacy-layout" "$HOME/layout"
reject
grep -q "Could not restore the Kiln bar entry" "$temp/rejected"
jq -e '.bar.layout.right == [{"id":"arzaroth.kiln","size":20}]' "$HOME/layout"
jq 'del(.bar.layout.left[1].size)' "$temp/legacy-layout" > "$HOME/layout"
reject
grep -q "changed the Kiln bar placement or settings" "$temp/rejected"
jq -e '.bar.layout == {left:[{"id":"other"}], right:[{"id":"arzaroth.kiln","size":20}]}' "$HOME/layout"
backup=$(sed -n 's/^Backup kept in //p' "$temp/rejected")
jq -e '.entry == {"id":"arzaroth.local-models"}' "$backup/bar.json"
rm "$HOME/drifted"
touch "$HOME/rewrite"
cp "$temp/legacy-layout" "$HOME/layout"
reject
grep -q "Could not restore the Kiln bar entry" "$temp/rejected"
jq -e '.bar.layout.right == [{"id":"arzaroth.kiln","size":30}]' "$HOME/layout"
rm "$HOME/drift" "$HOME/rewrite" "$HOME/drifted"
cp "$temp/legacy-layout" "$HOME/layout"
touch "$HOME/late" "$HOME/no-restore"
reject
grep -q "Could not restore the Kiln bar entry" "$temp/rejected"
rm "$HOME/no-restore"
cp "$temp/legacy-layout" "$HOME/layout"
touch "$HOME/late"
reject
[[ -f $legacy/previous && ! -e $target && ! -f $HOME/late ]]
jq -e '.bar.layout.left == [{"id":"other"},{"id":"arzaroth.local-models","size":12}]' "$HOME/layout"
scripts/install.sh
[[ ! -e $legacy && -d $target ]]
jq -e '.bar.layout.left == [{"id":"other"},{"id":"arzaroth.kiln","size":12}]' "$HOME/layout"
[[ ! -L $HOME/.local/bin/kiln ]]
mkdir -p "$target/.git"
reject
rmdir "$target/.git"
[[ ! -e $target/scripts && ! -e $target/tests ]]
ui=$(dirname "$(jq -er .entryPoints.barWidget "$target/manifest.json")")
[[ $ui == ui-* ]]
cmp manifest.json "$target/$ui/manifest.json"
jq -e '.id == "arzaroth.kiln" and (.barWidget.aliases | index("kiln") != null)' "$target/manifest.json"
cmp Widget.qml "$target/$ui/Widget.qml"
cmp ImageUpdates.qml "$target/$ui/ImageUpdates.qml"
[[ $("$HOME/.local/bin/kiln" --version) == "Kiln $version" ]]
"$HOME/.local/bin/kiln" list --json | jq -e '.models == []'
cmp qmldir "$target/$ui/qmldir"
tar -xzf "$release/$name.tar.gz" -C "$temp"
payload=$temp/$name/frontends/omarchy/$id
cmp "$payload/$ui/Models.js" Models.js
[[ -x $temp/$name/kiln && -f $payload/.kiln-install ]]
[[ $("$temp/$name/scripts/build.sh") == "$temp/$name/kiln" ]]
"$temp/$name/scripts/stage-widget.sh" "$temp/widget"
diff -r "$payload" "$temp/widget"
rm "$payload/.kiln-install"
if "$temp/$name/scripts/install.sh" > "$temp/rejected" 2>&1; then exit 1; fi
grep -q 'Missing Kiln widget marker' "$temp/rejected"
[[ -f $target/.kiln-install ]]
touch "$payload/.kiln-install"
mkdir -p "$temp/older/$tag"
legacy_payload=${payload%/*}/arzaroth.local-models
legacy_ui=$(dirname "$(jq -er .entryPoints.barWidget "$legacy_payload/manifest.json")")
[[ $legacy_ui == ui-* && $legacy_ui != "$ui" && -f $legacy_payload/.kiln-install ]]
for manifest in "$legacy_payload/manifest.json" "$legacy_payload/$legacy_ui/manifest.json"; do
    jq -e --arg version "$version" '.id == "arzaroth.local-models" and .version == $version and .barWidget.allowMultiple == false' "$manifest"
done
grep -Fq 'moduleName: "arzaroth.local-models"' "$legacy_payload/$legacy_ui/Widget.qml"
grep -Fq 'ipcTarget: moduleName' "$legacy_payload/$legacy_ui/Widget.qml"
diff -r --exclude=Widget.qml --exclude=manifest.json "$payload/$ui" "$legacy_payload/$legacy_ui"
cmp scripts/install.sh "$legacy_payload/.kiln-migrate.sh"
diff -r "$payload" "$legacy_payload/.kiln-next"
check_widget_migration() {
    local -x HOME="$temp/migration home"
    local -x XDG_CONFIG_HOME=$HOME/.config
    local old=$XDG_CONFIG_HOME/omarchy/plugins/arzaroth.local-models
    local new=$XDG_CONFIG_HOME/omarchy/plugins/arzaroth.kiln
    mkdir -p "${old%/*}" "$HOME/.local/bin" "$HOME/.local/share/kiln"
    echo cli > "$HOME/.local/bin/kiln"
    echo digest > "$HOME/.local/share/kiln/.kiln-install"
    cp -R "$legacy_payload" "$old"
    echo '{"bar":{"layout":{"left":[]}}}' > "$HOME/layout"
    scripts/install.sh --migrate-widget
    [[ -d $old && ! -e $new && ! -e $HOME/scans ]]
    echo '{"bar":{"layout":{"left":[{"id":"other"},{"id":"arzaroth.local-models","size":12}]}}}' > "$HOME/layout"
    cp "$HOME/layout" "$HOME/original"
    mkdir "$old/.git"
    reject --migrate-widget
    rmdir "$old/.git"
    mkdir "$old/.kiln-next/.git"
    reject --migrate-widget
    grep -q 'managed separately' "$temp/rejected"
    cmp "$HOME/original" "$HOME/layout"
    [[ ! -e $new && ! -e $old/.migration-started && ! -e $HOME/scans ]]
    rmdir "$old/.kiln-next/.git"
    mkdir "$new"
    reject --migrate-widget
    rmdir "$new"
    touch "$HOME/refuse"
    reject --migrate-widget
    cmp "$HOME/original" "$HOME/layout"
    [[ -d $old/.migration-started && ! -e $new ]]
    rm "$HOME/refuse"
    scripts/install.sh --migrate-widget
    [[ -d $old && ! -e $new ]]
    rmdir "$old/.migration-started"
    scripts/install.sh --migrate-widget
    scripts/install.sh --migrate-widget
    diff -r "$payload" "$new"
    [[ ! -e $old && $(<"$HOME/.local/bin/kiln") == cli && $(<"$HOME/.local/share/kiln/.kiln-install") == digest ]]
    jq -e '.bar.layout.left == [{id:"other"},{id:"arzaroth.kiln",size:12}]' "$HOME/layout"
}
check_widget_migration
cp "$legacy_payload/$legacy_ui/manifest.json" "$temp/$name/manifest.json"
sed -i 's/arzaroth\.kiln/arzaroth.local-models/g' "$temp/$name/scripts/stage-widget.sh"
rm -r "$payload"
tar -czf "$temp/older/$tag/$name.tar.gz" -C "$temp" "$name"
(cd "$temp/older/$tag" && sha256sum "$name.tar.gz" > SHA256SUMS)
KILN_DOWNLOAD_URL=file://$temp/older scripts/install.sh --version "$version"
[[ ! -e $target && -f $legacy/.kiln-install ]]
for path in "$legacy" "$target"; do
    if [[ $path == "$target" ]]; then
        mv "$legacy" "$target"
        cp "$temp/legacy-layout" "$HOME/layout"
    else
        jq '.bar.layout.left[1].id = "arzaroth.kiln"' "$temp/legacy-layout" > "$HOME/layout"
    fi
    cp "$HOME/layout" "$temp/mismatched"
    reject --uninstall
    grep -q 'differs from installed widget' "$temp/rejected"
    cmp "$temp/mismatched" "$HOME/layout"
    [[ -f $path/.kiln-install ]]
done
mv "$target" "$legacy"
CHANGE_NEIGHBOR=disable reject --uninstall
grep -q 'Other Omarchy bar entries changed' "$temp/rejected"
backup=$(sed -n 's/^Backup kept in //p' "$temp/rejected")
[[ -f $legacy/.kiln-install && -f $backup/bar.json ]]
jq -e '.bar.layout.left == [{id:"other",size:9}]' "$HOME/layout"
touch "$HOME/transient"
for key in 'custom label' '__proto__'; do
    jq --arg key "$key" '.bar.layout.left[1][$key] = 3' "$temp/legacy-layout" > "$HOME/layout"
    cp "$HOME/layout" "$temp/unsupported"
    rm -f "$HOME/removed"
    touch "$HOME/drop-once"
    reject
    grep -q 'Cannot safely restore' "$temp/rejected"
    [[ -f $HOME/drop-once && -f $legacy/.kiln-install && ! -e $target ]]
    cmp "$temp/unsupported" "$HOME/layout"
    rm "$HOME/drop-once"
    reject --uninstall
    grep -q 'Cannot safely restore' "$temp/rejected"
    [[ ! -e $HOME/removed && -f $legacy/.kiln-install ]]
    cmp "$temp/unsupported" "$HOME/layout"
done
for step in disable put; do
    cp "$temp/legacy-layout" "$HOME/layout"
    rm -f "$HOME/removed"
    CHANGE_NEIGHBOR=$step reject --uninstall
    grep -q "Could not restore the Kiln bar entry" "$temp/rejected"
    backup=$(sed -n 's/^Backup kept in //p' "$temp/rejected")
    [[ $(<"$HOME/removed") == arzaroth.local-models && -f $legacy/.kiln-install ]]
    jq -e '.entry.size == 12' "$backup/bar.json"
    jq -e --arg step "$step" '.bar.layout.left == ([{id:"other",size:9}] +
        if $step == "put" then [{id:"arzaroth.local-models"}] else [] end)' "$HOME/layout"
done
rm -f "$HOME/removed"
echo '{"bar":{"layout":{"right":["other","arzaroth.local-models"]}}}' > "$HOME/layout"
reject --uninstall
[[ $(<"$HOME/removed") == arzaroth.local-models && -f $legacy/.kiln-install ]]
jq -e '.bar.layout.right == ["other",{"id":"arzaroth.local-models"}]' "$HOME/layout"
if grep -q "Could not restore" "$temp/rejected"; then exit 1; fi
rm "$HOME/removed"
jq '.bar.layout.left[1].options = {enabled:false, label:"two words"}' "$temp/legacy-layout" > "$HOME/layout"
cp "$HOME/layout" "$temp/original-bar"
reject --uninstall
[[ $(<"$HOME/removed") == arzaroth.local-models && -f $legacy/.kiln-install && ! -e $HOME/skip-once ]]
jq -e --slurpfile before "$temp/original-bar" '. == $before[0]' "$HOME/layout"
rm "$HOME/transient"
cp "$temp/legacy-layout" "$HOME/layout"
touch "$HOME/refuse-disable"
cp "$HOME/layout" "$temp/before-disable"
reject --uninstall
grep -q 'Omarchy did not disable Kiln' "$temp/rejected"
cmp "$HOME/layout" "$temp/before-disable"
[[ -f $legacy/.kiln-install && ! -e $target ]]
rm "$HOME/refuse-disable"
touch "$HOME/unreadable"
reject --uninstall
backup=$(sed -n 's/^Backup kept in //p' "$temp/rejected")
grep -q 'Could not restore the Kiln bar entry' "$temp/rejected"
[[ -f $legacy/.kiln-install ]]
jq -e '.section == "left" and .index == 1 and .entry == {"id":"arzaroth.local-models","size":12}' "$backup/bar.json"
rm "$HOME/unreadable" "$HOME/no-query"
jq '.bar.layout.right = ["other-widget"]' "$temp/legacy-layout" > "$HOME/layout"
touch "$HOME/disable-error" "$HOME/no-scan"
scripts/install.sh --uninstall > "$temp/uninstalled" 2> "$temp/warnings"
grep -q 'Disable reported an error' "$temp/warnings"
grep -q 'Retry with omarchy-shell shell rescanPlugins' "$temp/warnings"
jq -e '.bar.layout == {left:[{"id":"other"}],right:["other-widget"]}' "$HOME/layout"
rm "$HOME/disable-error" "$HOME/no-scan"
saved=$(sed -n 's/^Removed .* Backup kept in //p' "$temp/uninstalled")
[[ $(<"$HOME/removed") == arzaroth.local-models && ! -e $legacy && -f $saved/.kiln-install ]]
mv "$saved" "$legacy"
cp "$temp/legacy-layout" "$HOME/layout"
rm "$HOME/removed"
cat > "$temp/bin/mv" <<'RACE'
#!/usr/bin/env bash
set -eu
if [[ $1 == -T && $3 == */.arzaroth.local-models.bak.*/old && -n ${RECREATE:-} ]]; then
    /usr/bin/mv "$@"
    mkdir "${2%/*}/$RECREATE"
    touch "${2%/*}/$RECREATE/replacement"
    exit 0
elif [[ $1 == -Tn && $2 == */old && -f $HOME/swap-restore ]]; then
    /usr/bin/mv "$2" "$2.displaced"
    mkdir "$2"
    touch "$2/.kiln-install" "$2/replacement"
elif [[ $1 == -Tn && $2 == */failed && -f $HOME/taken ]]; then
    mkdir "$3"
    touch "$3/newcomer"
elif [[ -f $HOME/disappear && $1 == -Tf && ( $2 == */marker || $2 == */bin ) ]]; then
    exit 1
elif [[ $1 == -T && $2 == */arzaroth.kiln && $3 == */failed ]]; then
    if [[ -f $HOME/disappear ]]; then
        /usr/bin/mv "$2" "$HOME/gone"
        exit 1
    fi
    /usr/bin/mv "$2" "$HOME/published"
    mkdir "$2"
    ln "$HOME/published/.kiln-install" "$2/.kiln-install"
    touch "$2/unrelated"
elif [[ $1 == -T && $2 == */arzaroth.local-models && $3 == */old && ! -f $HOME/late ]]; then
    /usr/bin/mv "$2" "$HOME/original"
    mkdir "$2"
    touch "$2/.kiln-install" "$2/replacement"
    if [[ $3 == */.arzaroth.local-models.bak.*/old ]]; then mkdir "$2/.git"; fi
fi
exec /usr/bin/mv "$@"
RACE
chmod +x "$temp/bin/mv"
for path in "$legacy" "$target"; do
    RECREATE=${path##*/} reject --uninstall
    grep -q "Another Kiln plugin appeared during uninstall" "$temp/rejected"
    backup=$(sed -n 's/^Backup kept in //p' "$temp/rejected")
    [[ -f $path/replacement && -f $backup/old/.kiln-install && ! -e $HOME/removed ]]
    cmp "$temp/legacy-layout" "$HOME/layout"
    mv "$path" "$temp/after-move-${path##*/}"
    mv "$backup/old" "$legacy"
done
touch "$HOME/swap-restore" "$HOME/late" "$HOME/refuse-disable"
cp "$HOME/scans" "$temp/before-swap"
reject --uninstall
grep -Fq "Plugin paths changed during rollback. Check $target and $legacy" "$temp/rejected"
backup=$(sed -n 's/^Backup kept in //p' "$temp/rejected")
[[ -f $legacy/replacement && -f $backup/old.displaced/.kiln-install && -f $backup/bar.json ]]
cmp "$temp/before-swap" "$HOME/scans"
cmp "$temp/legacy-layout" "$HOME/layout"
mv "$legacy" "$temp/rollback-replacement"
mv "$backup/old.displaced" "$legacy"
rm "$HOME/swap-restore" "$HOME/refuse-disable"
touch "$HOME/reinstall" "$HOME/late"
reject --uninstall
grep -q "Another Kiln plugin appeared during uninstall" "$temp/rejected"
backup=$(sed -n 's/^Backup kept in //p' "$temp/rejected")
[[ -f $legacy/replacement && -f $backup/old/.kiln-install && -f $backup/bar.json ]]
[[ $(<"$HOME/removed") == arzaroth.local-models ]]
jq -e '.bar.layout.left == [{id:"other"}]' "$HOME/layout"
mv "$legacy" "$temp/after-disable"
mv "$backup/old" "$legacy"
rm "$HOME/reinstall" "$HOME/late" "$HOME/removed"
cp "$temp/legacy-layout" "$HOME/layout"
reject --uninstall
grep -q "Plugin directory changed" "$temp/rejected"
[[ -d $legacy/.git && -f $legacy/replacement && ! -e $HOME/removed ]]
mv "$legacy" "$temp/git-replacement"
mv "$HOME/original" "$legacy"
reject
grep -q "Plugin directory changed" "$temp/rejected"
[[ -f $legacy/replacement && -f $HOME/original/.kiln-install && ! -e $target ]]
mv "$legacy" "$temp/replacement"
mv "$HOME/original" "$legacy"
touch "$HOME/disappear" "$HOME/late"
reject
grep -q "Could not move the failed widget" "$temp/rejected"
backup=$(sed -n 's/^Backup kept in //p' "$temp/rejected")
[[ -f $backup/bin && -f $backup/marker && ! -e $target && -f $legacy/.kiln-install ]]
jq -e '.bar.layout.left == [{"id":"other"},{"id":"arzaroth.local-models","size":12}]' "$HOME/layout"
rm "$HOME/disappear"
touch "$HOME/late"
reject
backup=$(sed -n 's/^Backup kept in //p' "$temp/rejected")
[[ -f $target/unrelated && $target/.kiln-install -ef $HOME/published/.kiln-install ]]
[[ -f $backup/old/.kiln-install && ! -e $legacy && ! -e $backup/failed ]]
jq -e '.bar.layout.left == [{"id":"other"},{"id":"arzaroth.kiln","size":12}]' "$HOME/layout"
mv "$target" "$temp/displaced"
mv "$backup/old" "$legacy"
cp "$temp/legacy-layout" "$HOME/layout"
mv "$HOME/published" "$temp/first-published"
touch "$HOME/late" "$HOME/taken"
reject
backup=$(sed -n 's/^Backup kept in //p' "$temp/rejected")
[[ -f $target/newcomer && -f $backup/failed/unrelated && -f $backup/old/.kiln-install && ! -e $legacy ]]
grep -q "Replaced plugin kept in" "$temp/rejected"
mv "$target" "$temp/newcomer"
mv "$backup/old" "$legacy"
cp "$temp/legacy-layout" "$HOME/layout"
rm "$HOME/taken"
rm "$temp/bin/mv"
echo removed > "$HOME/compete"
reject
grep -q 'Plugin directory changed' "$temp/rejected"
if grep -q 'Could not restore the Kiln bar entry' "$temp/rejected"; then exit 1; fi
[[ -f $legacy/.kiln-install && ! -e $target && -f $HOME/removed-after-verify ]]
jq -e --slurpfile before "$temp/legacy-layout" '. == $before[0]' "$HOME/layout"
rm "$HOME/removed-after-verify"
for conflict in alternate symlink; do
    cp "$temp/legacy-layout" "$HOME/layout"
    echo "$conflict" > "$HOME/compete"
    reject
    backup=$(sed -n 's/^Backup kept in //p' "$temp/rejected")
    [[ -f $backup/old/.kiln-install && -f $backup/bar.json ]]
    grep -q "Plugin paths changed during rollback" "$temp/rejected"
    jq -e '.bar.layout.left == [{"id":"other"},{"id":"arzaroth.kiln","size":12}]' "$HOME/layout"
    if [[ $conflict == symlink ]]; then
        [[ -L $target && -f $HOME/moved/.kiln-install && ! -e $legacy ]]
        rm "$target"
    else
        [[ -f $legacy/unrelated && ! -e $target ]]
        mv "$legacy" "$temp/late-alternate"
    fi
    mv "$backup/old" "$legacy"
done
rm "$HOME/compete"
cp "$temp/legacy-layout" "$HOME/layout"
mkdir "$temp/race"
cp -R scripts manifest.json qmldir ./*.qml ./*.js i18n LICENSE "$temp/race/"
cat > "$temp/race/scripts/install-core.sh" <<'BUILD'
#!/usr/bin/env bash
set -eu
jq 'del(.bar.layout.left[1])' "$HOME/layout" > "$HOME/changed"
mv "$HOME/changed" "$HOME/layout"
exit 1
BUILD
if "$temp/race/scripts/install.sh" > "$temp/rejected" 2>&1; then exit 1; fi
[[ -f $legacy/.kiln-install && ! -e $target ]]
jq -e '.bar.layout.left == [{id:"other"}]' "$HOME/layout"
cp "$temp/legacy-layout" "$HOME/layout"
cp scripts/install-core.sh "$temp/race/scripts/install-core.sh"
cat >> "$temp/race/scripts/install-core.sh" <<'RACE'
other=$HOME/.config/omarchy/plugins/${RACE_ID:-arzaroth.kiln}
mkdir "$other"
if [[ ! -f $HOME/empty-race ]]; then touch "$other/.kiln-install" "$other/unrelated"; fi
RACE
if RACE_ID=arzaroth.local-models "$temp/race/scripts/install.sh" > "$temp/rejected" 2>&1; then exit 1; fi
grep -q "Another Kiln plugin appeared" "$temp/rejected"
backup=$(sed -n 's/^Backup kept in //p' "$temp/rejected")
[[ -f $legacy/unrelated && ! -e $target && -f $backup/old/.kiln-install ]]
mv "$legacy" "$temp/alternate"
mv "$backup/old" "$legacy"
if "$temp/race/scripts/install.sh" > "$temp/rejected" 2>&1; then exit 1; fi
backup=$(sed -n 's/^Backup kept in //p' "$temp/rejected")
[[ -f $target/unrelated && ! -e $legacy && -f $backup/old/.kiln-install ]]
mv "$target" "$temp/unrelated"
mv "$backup/old" "$legacy"
jq -e '.bar.layout.left == [{"id":"other"},{"id":"arzaroth.local-models","size":12}]' "$HOME/layout"
cp "$temp/string-layout" "$HOME/layout"
scripts/install.sh --release
[[ ! -e $legacy && -f $target/.kiln-install ]]
jq -e '.bar.layout.right == ["before",{id:"arzaroth.kiln"},{id:"after"}]' "$HOME/layout"
touch "$HOME/empty-race"
if "$temp/race/scripts/install.sh" > "$temp/rejected" 2>&1; then exit 1; fi
backup=$(sed -n 's/^Backup kept in //p' "$temp/rejected")
[[ -d $target && ! -e $target/.kiln-install && -f $backup/old/.kiln-install ]]
rmdir "$target"
mv "$backup/old" "$target"
cp scripts/install-core.sh "$temp/race/scripts/install-core.sh"
cat >> "$temp/race/scripts/install-core.sh" <<'BUILD'
old=$(pwd -P)
[[ $old == "$HOME"/.config/omarchy/plugins/.kiln.*/old && -f $old/before-build ]]
if [[ $CHANGE_BACKUP == git ]]; then
    mkdir "$old/.git"
else
    mv "$old" "$old.displaced"
    if [[ $CHANGE_BACKUP != rename ]]; then
        mkdir "$old"
        touch "$old/.kiln-install" "$old/replacement"
    fi
fi
[[ $CHANGE_BACKUP != fail ]]
BUILD
for change in git rename replace fail; do
    touch "$target/before-build"
    if (cd "$target" && CHANGE_BACKUP=$change "$temp/race/scripts/install.sh") > "$temp/changed-backup" 2>&1; then
        [[ $change != fail && -f $target/.kiln-install && ! -e $target/before-build ]]
    else
        [[ $change == fail && ! -e $target ]]
    fi
    grep -q "Saved plugin changed" "$temp/changed-backup"
    backup=$(sed -n 's/^Backup kept in //p' "$temp/changed-backup")
    [[ -d $backup && ! -e $legacy ]]
    case $change in
        git) [[ -d $backup/old/.git && -f $backup/old/before-build ]] ;;
        rename) [[ ! -e $backup/old && -f $backup/old.displaced/before-build ]] ;;
        replace|fail) [[ -f $backup/old/replacement && -f $backup/old.displaced/before-build ]] ;;
    esac
    if [[ $change == fail ]]; then mv "$backup/old.displaced" "$target"; fi
done
cp "$temp/legacy-layout" "$HOME/layout"
touch "$HOME/late"
reject
[[ -f $target/.kiln-install && ! -e $legacy && ! -f $HOME/late ]]
jq -e --slurpfile before "$temp/legacy-layout" '. == $before[0]' "$HOME/layout"
scripts/install.sh --release
scripts/install.sh --release
jq -e '[.bar.layout[][] | .id] == ["other","arzaroth.kiln"]' "$HOME/layout"
echo '{"bar":{"layout":{"left":[{"id":"arzaroth.local-models"}],"right":[{"id":"arzaroth.kiln"}]}}}' > "$HOME/layout"
reject
grep -q 'Multiple Kiln widgets' "$temp/rejected"
for layout in '{}' '{"bar":{"layout":null}}' '{"bar":{"layout":{"left":"bad"}}}' \
    '{"bar":{"layout":{"right":[null]}}}' '{"bar":{"layout":{"right":[{}]}}}' \
    '{"bar":{"layout":{"right":[{"id":42}]}}}' '{"bar":{"layout":{"right":[{"id":""}]}}}'; do
    echo "$layout" > "$HOME/layout"
    reject
    grep -q 'Invalid Omarchy bar layout' "$temp/rejected"
done
[[ ! -e $legacy && -f $target/.kiln-install ]]
rm -f "$HOME/removed"
for reads in readable twice; do
    echo '{"bar":{"layout":{"right":["other"]}}}' > "$HOME/layout"
    if [[ $reads == twice ]]; then echo twice > "$HOME/retry-enable"; fi
    MOVE_ADDITION=yes reject --release
    if [[ $reads == readable ]]; then grep -q 'requested position' "$temp/rejected"; fi
    grep -q 'Could not restore the Kiln bar entry' "$temp/rejected"
    [[ ! -e $HOME/removed && -f $target/.kiln-install ]]
    jq -e '.bar.layout.right == [{id:"arzaroth.kiln"},"other"]' "$HOME/layout"
done
rm "$HOME/enables"
echo '{"bar":{"layout":{"right":[{"id":"omarchy.tray"},"last"]}}}' > "$HOME/layout"
for result in success error; do
    if [[ $result == error ]]; then touch "$HOME/plain-error"; fi
    reject --release
    [[ $(<"$HOME/enables") == arzaroth.kiln && $(<"$HOME/removed") == arzaroth.kiln ]]
    [[ ! -e $HOME/skip-once && ! -e $HOME/skip-twice && -f $target/.kiln-install ]]
    jq -e '.bar.layout.right == [{id:"omarchy.tray"},"last"]' "$HOME/layout"
    rm "$HOME/enables" "$HOME/removed"
done
rm "$HOME/plain-error"
: > "$HOME/retry-enable"
scripts/install.sh --release
scripts/install.sh --release
[[ $(<"$HOME/enables") == arzaroth.kiln && ! -f $HOME/skip-once ]]
rm "$HOME/retry-enable"
jq -e '.bar.layout.right == [{id:"omarchy.tray"},{id:"arzaroth.kiln"},"last"]' "$HOME/layout"
marker=$HOME/.local/share/kiln/.kiln-install
: > "$marker"
scripts/install-core.sh
[[ $(<"$marker") == "$(sha256sum < "$HOME/.local/bin/kiln" | cut -d' ' -f1)" ]]
mkdir "$temp/source"
cp -R scripts manifest.json qmldir ./*.qml ./*.js i18n LICENSE "$temp/source/"
printf '\n' >> "$temp/source/Models.js"
"$temp/source/scripts/install.sh"
changed=$(dirname "$(jq -er .entryPoints.barWidget "$target/manifest.json")")
[[ $changed != "$ui" && ! -e $target/$ui ]]
cmp "$temp/source/Models.js" "$target/$changed/Models.js"
echo '{"bar":{"layout":{"right":[]}}}' > "$HOME/layout"
touch "$target/previous" "$HOME/refuse"
printf 'old' >> "$HOME/.local/bin/kiln"
cp "$HOME/.local/bin/kiln" "$temp/old"
reject
grep -q "managed separately" "$temp/rejected"
: > "$marker"
reject
grep -q "Unverified Kiln installation" "$temp/rejected"
cmp "$temp/old" "$HOME/.local/bin/kiln"
sha256sum < "$temp/old" | cut -d' ' -f1 > "$HOME/.local/share/kiln/.kiln-install"
(umask 077; reject --release)
[[ $(stat -c %a "$HOME/.local/bin/kiln") == 755 ]]
[[ -e $target/previous ]]
cmp "$temp/old" "$HOME/.local/bin/kiln"
rm "$HOME/refuse"
touch "$HOME/hidden"
reject --release
grep -q "did not discover" "$temp/rejected"
[[ -e $target/previous ]]
rm "$HOME/hidden"
scripts/install.sh --version "$version"
[[ ! -e $target/previous ]]
bash < scripts/install.sh
cmp Models.js "$target/$ui/Models.js"
"$HOME/.local/bin/kiln" init
[[ -s $HOME/.config/kiln/stack/compose.yaml && -s $HOME/.config/kiln/stack/litellm.yaml ]]
printf 'corrupt\n' >> "$release/$name.tar.gz"
reject --version "$tag"
grep -q 'checksum mismatch' "$temp/rejected"
scripts/install.sh --uninstall
[[ $(<"$HOME/removed") == "$id" ]]
echo "Packaging and isolated installation checks passed"

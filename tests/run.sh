#!/bin/bash
set -euo pipefail

cd "$(dirname "$0")/.."
node --test tests/models.test.mjs
omarchy plugin validate .
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
shell=${OMARCHY_PATH:-/usr/share/omarchy}/shell
mkdir -p "$work"/{config,bin,home/.config/omarchy/defaults}
ln -s "$shell/Commons" "$shell/Ui" "$work/config/"
ln -s "$PWD" "$work/config/plugin"
cp tests/shell.qml "$work/config/"
echo local > "$work/home/.config/omarchy/defaults/agent"
echo alpha > "$work/home/.config/omarchy/defaults/local-model"
ln -s /usr/bin/timeout "$work/bin/timeout"
cat > "$work/bin/omarchy-models" <<'MOCK'
#!/bin/bash
case "$*" in
    "list --json") echo '[{"id":"beta","kind":"text","available":true,"best":true}]' ;;
    "status --json") echo '{"models":{"alpha":{"recipe":"alpha","memory_kind":"ram","kind":"text","unit":"active","sub_state":"running"}}}' ;;
    "memory --json") echo '{"alpha":12.3}' ;;
    "network --json") echo '{"can_share":true,"models":{"box/alpha":{"id":"box/alpha","recipe":"alpha","host":"box","dns":"box.example","kind":"text","unit":"active"}}}' ;;
    *) printf '%s\n' "$*" >> "$HOME/actions"; echo "mock refusal" >&2; exit 1 ;;
esac
MOCK
mkdir -p "$work/home/.local/bin"
cat > "$work/home/.local/bin/kiln" <<'MOCK'
#!/bin/bash
if [[ $1 == services && $2 == list ]]; then
    echo '{"fresh":true,"problem":null,"nvidia":true,"ram":32,"gpu":12,"token":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","settings":{"nvidia":false,"context":"128k","port":8080},"rows":[{"id":"ollama","state":"available","router":true,"image":"demo"},{"id":"strata","state":"available","router":true},{"id":"litellm","state":"available","router":false},{"id":"open-webui","state":"available","router":true}]}'
elif [[ $1 == services && $2 == install ]]; then
    [[ $# == 4 && $3 == --data ]] || exit 1
    /usr/bin/jq -e '. == {service:"ollama", nvidia:true, token:("a" * 64)}' <<< "$4" >/dev/null || exit 1
    echo '{"service":"litellm","stage":"pullImage"}'
    echo '{"service":"ollama","stage":"healthy"}'
elif [[ $* == "images check" ]]; then
    echo '{"daily":false,"due":false,"offers":{"strata":{"container":"aabbccddeeff","image":"ghcr.io/niko1221/strata:0.2.27-cuda13","token":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","versions":["0.2.31-cuda13"]}},"skipped":{},"rollbacks":{}}'
elif [[ $* == "images update strata 0.2.31-cuda13 --token aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa --apply" ]]; then
    echo '{"service":"strata","stage":"pullImage"}'
    : > "$HOME/recreated"
    echo '{"service":"strata","stage":"healthy"}'
elif [[ $1 == catalog ]]; then
    case "$2" in
        engines) echo '["ollama"]' ;;
        search) echo '["demo"]' ;;
        variants) echo '["4b"]' ;;
        preview) echo '{"model":"demo:4b","free":{"ram":10,"disk":30,"gpu":5},"need":4,"cache":1,"disk":3,"verdict":"gpuFit","token":"preview"}' ;;
        install)
            [[ $4 == *'"token":"preview"'* ]] || exit 1
            echo '{"stage":"pulling","completed":5,"total":10}'
            exec /usr/bin/sleep 10 ;;
        *) exit 1 ;;
    esac
elif [[ $* != "list --json" ]]; then
    echo "$*" >> "$HOME/actions"
    exit 1
elif [[ -f $HOME/recreated ]]; then
    echo '{"models":[],"services":{"strata":{"id":"bbccddeeff00","image":"ghcr.io/niko1221/strata:0.2.31-cuda13","running":true,"health":"healthy"}},"images":{"daily":false,"due":false,"offers":{},"skipped":{},"rollbacks":{"strata":{"previous":"ghcr.io/niko1221/strata:0.2.27-cuda13","image":"ghcr.io/niko1221/strata:0.2.31-cuda13","token":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"}}}}'
elif [[ -f $HOME/actions ]]; then
    echo '{"models":[{"runtime":"strata","model":"test-q","id":"strata/test-q","loaded":false}],"services":{"strata":{"id":"aabbccddeeff","image":"ghcr.io/niko1221/strata:0.2.27-cuda13","running":true,"health":"healthy"}},"images":{"daily":false,"due":false,"offers":{},"skipped":{},"rollbacks":{}}}'
else
    echo '{"models":[],"services":{}}'
fi
MOCK
chmod +x "$work/bin/omarchy-models" "$work/home/.local/bin/kiln"
qs=$(command -v quickshell)
export EXPECTED_VERSION
EXPECTED_VERSION=$(jq -er .version manifest.json)
QT_QPA_PLATFORM=offscreen HOME="$work/home" PATH="$work/bin" /usr/bin/timeout 15 "$qs" -p "$work/config" --no-color > "$work/log" 2>&1 || { cat "$work/log"; exit 1; }
if ! grep -q 'MANAGER_PASS' "$work/log" || grep -Eq 'MANAGER_FAIL|ERROR|WARN scene' "$work/log"; then
    cat "$work/log"
    exit 1
fi
[[ $(cat "$work/home/actions") == "remove alpha" ]]
[[ $(cat "$work/home/.config/kiln/harness") == "pi" ]]
echo "Quickshell panel and command checks passed"

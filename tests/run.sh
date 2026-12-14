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
    "status --json") echo '{"models":{"alpha":{"recipe":"alpha","kind":"text","unit":"active","sub_state":"running"}}}' ;;
    "memory --json") echo '{"alpha":12.3}' ;;
    "network --json") echo '{"can_share":true,"models":{"box/alpha":{"id":"box/alpha","recipe":"alpha","host":"box","dns":"box.example","kind":"text","unit":"active"}}}' ;;
    *) printf '%s\n' "$*" >> "$HOME/actions"; echo "mock refusal" >&2; exit 1 ;;
esac
MOCK
mkdir -p "$work/home/.local/bin"
cat > "$work/home/.local/bin/kiln" <<'MOCK'
#!/bin/bash
if [[ $* != "list --json" ]]; then
    echo "$*" >> "$HOME/actions"
    exit 1
elif [[ -f $HOME/actions ]]; then
    echo '{"models":[{"runtime":"strata","model":"test-q","id":"strata/test-q","loaded":false}],"services":{"strata":{"id":"aabbccddeeff","running":true,"health":"healthy"}}}'
else
    echo '{"models":[],"services":{}}'
fi
MOCK
chmod +x "$work/bin/omarchy-models" "$work/home/.local/bin/kiln"
qs=$(command -v quickshell)
export EXPECTED_VERSION
EXPECTED_VERSION=$(jq -er .version manifest.json)
HOME="$work/home" PATH="$work/bin" /usr/bin/timeout 15 "$qs" -p "$work/config" --no-color > "$work/log" 2>&1 || { cat "$work/log"; exit 1; }
if ! grep -q 'MANAGER_PASS' "$work/log" || grep -Eq 'MANAGER_FAIL|ERROR|WARN scene' "$work/log"; then
    cat "$work/log"
    exit 1
fi
[[ $(cat "$work/home/actions") == "remove alpha" ]]
echo "Quickshell panel and command checks passed"

#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
if [[ -f kiln ]]; then
    echo "$PWD/kiln"
elif [[ -n ${KILN_BIN:-} ]]; then
    realpath "$KILN_BIN"
else
    cargo build --release --locked --bin kiln --message-format=json-render-diagnostics |
        jq -ser '[.[] | select(.reason == "compiler-artifact" and .target.name == "kiln" and .executable)] | last.executable'
fi

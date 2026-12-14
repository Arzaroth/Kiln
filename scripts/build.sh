#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
if [[ -f kiln ]]; then
    echo "$PWD/kiln"
elif [[ -n ${KILN_BIN:-} ]]; then
    realpath "$KILN_BIN"
else
    cargo build --release --locked --bin kiln
    realpath "${CARGO_TARGET_DIR:-target}/release/kiln"
fi

#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
if [[ -n ${KILN_BIN:-} ]]; then
    realpath "$KILN_BIN"
elif [[ -f kiln ]]; then
    echo "$PWD/kiln"
else
    cargo build --release --locked --bin kiln
    realpath "${CARGO_TARGET_DIR:-target}/release/kiln"
fi

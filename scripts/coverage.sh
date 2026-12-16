#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
case "${1:-}" in
    ""|--html|--lcov|--check) ;;
    *) echo "Usage: scripts/coverage.sh [--check|--html|--lcov]" >&2; exit 1 ;;
esac
for cmd in cargo cargo-llvm-cov node python3 bashcov jq; do
    command -v "$cmd" >/dev/null || { echo "Missing $cmd. See README.md under Development." >&2; exit 1; }
done
python3 -m qoverage --importpath >/dev/null || { echo 'Install with pip install -r tests/requirements.txt' >&2; exit 1; }
[[ -x /usr/lib/qt6/bin/qml ]] || command -v qml6 >/dev/null || { echo 'Install Qt 6 Declarative' >&2; exit 1; }
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export COVERAGE_FILE="$work/.coverage"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}/coverage"
eval "$(cargo llvm-cov show-env --sh)"
cargo llvm-cov clean --workspace
cargo build --locked --workspace
cargo test --locked --workspace
export KILN_BIN="$CARGO_LLVM_COV_TARGET_DIR/debug/kiln"
python3 -m coverage run --source=crates/kiln-core/helpers -m unittest discover -s tests
cargo llvm-cov report --lcov --output-path "$work/rust.lcov"
python3 -m coverage json -o "$work/python.json"
node --test --experimental-test-coverage --test-coverage-include='**/*.js' --test-reporter=lcov tests/*.mjs > "$work/node.lcov"
tests/qml/run.sh "$work/qml.log"
KILN_BASH_REPORT="$work/bash" timeout --verbose 180 bashcov tests/distribution.sh > "$work/bash.log" 2>&1 || {
    status=$?
    cat "$work/bash.log"
    exit "$status"
}
mkdir -p coverage
python3 tests/report.py "$work" "${1:-}"

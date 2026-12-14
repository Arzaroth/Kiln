#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
case "${1:-}" in
    ""|--html|--lcov|--check) ;;
    *) echo "Usage: scripts/coverage.sh [--check|--html|--lcov]" >&2; exit 1 ;;
esac
for cmd in node python3 bashcov jq; do
    command -v "$cmd" >/dev/null || { echo "Missing $cmd. See README.md under Development." >&2; exit 1; }
done
python3 -m qoverage --importpath >/dev/null || { echo 'Install with pip install -r tests/requirements.txt' >&2; exit 1; }
[[ -x /usr/lib/qt6/bin/qml ]] || command -v qml6 >/dev/null || { echo 'Install Qt 6 Declarative' >&2; exit 1; }
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export COVERAGE_FILE="$work/.coverage"
python3 -m coverage run --source=kiln -m unittest discover -s tests
python3 -m coverage json -o "$work/python.json"
node --test --experimental-test-coverage --test-coverage-include='**/*.js' --test-reporter=lcov tests/*.mjs > "$work/node.lcov"
tests/qml/run.sh "$work/qml.log"
KILN_BASH_REPORT="$work/bash" timeout 60 bashcov tests/distribution.sh > "$work/bash.log" 2>&1 || { cat "$work/bash.log"; exit 1; }
mkdir -p coverage
python3 tests/report.py "$work" "${1:-}"

#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/../.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/plugin"
cp -- *.qml *.js "$work/plugin"
cp tests/qml/drive.qml "$work"

imports=(-I "$PWD/tests/qml/stubs")
if [[ -n ${1:-} ]]; then
    qml_import=$(python3 -m qoverage --importpath)
    imports+=(-I "$qml_import")
    qmldom=$qml_import/../bundled_qmldom/qmldom
    if ! "$qmldom" --version >/dev/null 2>&1; then
        qmldom=/usr/lib/qt6/bin/qmldom
    fi
    (
        cd "$work/plugin"
        python3 - <<'PY'
from pathlib import Path
import re
for path in Path().glob("*.qml"):
    path.write_text(re.sub(r"[\U00010000-\U0010ffff]", lambda m: "\\u{%X}" % ord(m[0]), path.read_text()))
PY
        timeout 30 python3 -m qoverage instrument -q "$qmldom" -g '*.qml' -i -n \
            > "$work/instrument" 2>&1 || { cat "$work/instrument"; exit 1; }
        sed -i '/^pragma ComponentBehavior: Bound/d;1i pragma ComponentBehavior: Bound' Widget.qml Manager.qml AddModel.qml Studio.qml
        sed -i '1i .pragma library\n.import QoverageSingleton 1.0 as QoverageSingleton' ./*.qoverage.js
    )
fi

export QT_QPA_PLATFORM=offscreen QT_FORCE_STDERR_LOGGING=1
qml=/usr/lib/qt6/bin/qml
[[ -x $qml ]] || qml=qml6
log=${1:-"$work/qml.log"}
if ! timeout 30 "$qml" "${imports[@]}" "$work/drive.qml" > "$log" 2>&1 ||
    ! grep -q KILN_PASS "$log" || grep -v QOVERAGERESULT "$log" | grep -E 'Error:|^file:'; then
    grep -v QOVERAGERESULT "$log" >&2
    exit 1
fi
echo "Qt panel checks passed"

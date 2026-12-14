import html
import json
import os
from pathlib import Path
import re
import sys

work = Path(sys.argv[1])
mode = sys.argv[2]
files = {*Path("crates").rglob("*.py"), *Path("crates").rglob("*.rs"), *Path().glob("*.js"), *Path().glob("*.qml"), *Path("scripts").glob("*.sh")}
files.remove(Path("scripts/coverage.sh"))
files.remove(Path("crates/kiln-core/src/tests.rs"))
hits = {path: {} for path in files}


def merge(path, values):
    for line, count in enumerate(values, 1):
        if count is not None:
            hits[path][line] = hits[path].get(line, 0) + count


for name, data in json.loads((work / "python.json").read_text())["files"].items():
    hits[Path(name)] = {line: 1 for line in data["executed_lines"]}
    hits[Path(name)].update({line: 0 for line in data["missing_lines"]})

for record in ((work / "node.lcov").read_text() + (work / "rust.lcov").read_text()).split("end_of_record"):
    source = re.search(r"^SF:(.+)$", record, re.M)
    if source:
        path = Path(source[1]).resolve().relative_to(Path.cwd())
        if path not in hits:
            continue
        for line, count in re.findall(r"^DA:(\d+),(\d+)", record, re.M):
            hits[path][int(line)] = int(count)

pattern = r'<QOVERAGERESULT file="([^"]+)">(\[.*?\])</QOVERAGERESULT>'
for name, data in re.findall(pattern, (work / "qml.log").read_text()):
    merge(Path(Path(name).name), json.loads(data))

for result in json.loads((work / "bash/.resultset.json").read_text()).values():
    for name, data in result["coverage"].items():
        path = Path(name).relative_to(Path.cwd())
        if path in hits:
            merge(path, data["lines"])

missed = {}
total = 0
for path, lines in hits.items():
    if not lines:
        sys.exit(f"No coverage data for {path}")
    total += len(lines)
    missed[path] = sorted(line for line, count in lines.items() if not count)

covered = total - sum(map(len, missed.values()))
percent = 100 * covered / total
summary = f"Kiln line coverage {covered}/{total} ({percent:.2f}%)"
print(summary)
for path in sorted(files, key=lambda p: (-len(missed[p]), p)):
    print(f"{path!s:24} {len(missed[path]):3} missed", *missed[path])

if mode == "--check":
    floor = float(os.environ.get("KILN_COVERAGE_FLOOR", 98))
    if not 0 <= floor <= percent:
        sys.exit(f"Coverage must reach {floor}%")
elif mode == "--lcov":
    with Path("coverage/lcov.info").open("w") as out:
        for path in sorted(files):
            print(f"SF:{path}", file=out)
            for line, count in sorted(hits[path].items()):
                print(f"DA:{line},{count}", file=out)
            print(f"LF:{len(hits[path])}", file=out)
            print(f"LH:{len(hits[path]) - len(missed[path])}", file=out)
            print("end_of_record", file=out)
elif mode == "--html":
    with Path("coverage/index.html").open("w") as out:
        print(f'<!doctype html><meta charset="utf-8"><title>{summary}</title><h1>{summary}</h1>', file=out)
        for path in sorted(files):
            print(f"<h2>{html.escape(str(path))}</h2><pre>", file=out)
            for i, line in enumerate(path.read_text().splitlines(), 1):
                row = f"{i:4} {hits[path].get(i, ''):5}  {html.escape(line)}"
                print(f"<mark>{row}</mark>" if i in missed[path] else row, file=out)
            print("</pre>", file=out)

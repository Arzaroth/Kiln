# Testing

See [development setup](../../README.md#development) for dependencies. Use a disposable home and a mock command path for any new shell tests.

| Command | Boundary exercised |
| --- | --- |
| `python3 -m unittest discover -s tests` | Adoption, rollback, CLI, runtime APIs, local HTTP streaming, service and client isolation |
| `node --test tests/*.mjs` | Actual JavaScript in a V8 context, malformed JSON, identity checks and translations |
| `tests/qml/run.sh` | Qt Quick with shell modules and process responses supplied by fixtures |
| `tests/run.sh` | Installed Omarchy controls and Quickshell with temporary defaults and a simulated CLI |
| `tests/distribution.sh` | Reproducible builds, CLI version, changed widget paths on same-version upgrades, checksum failures and rollback |

`scripts/coverage.sh --check` adds covered and measured lines across coverage.py, Node V8, Qoverage and Bashcov. CI requires 98%. Only test infrastructure is outside the measurement. Missing source data fails the report. The default prints missed lines per file. Use `--lcov` or `--html` for files under coverage/. Set KILN_COVERAGE_FLOOR to test a stricter local threshold.

Qoverage indexes source using Qt UTF-16 offsets. The test runner escapes supplementary glyphs and restores the position of bound-component pragmas in a temporary instrumented copy. The unmodified Qt run guards against instrumentation changing behavior. Each QML component instance may emit a separate counter array for the same file. Sum those arrays by source line before counting coverage.

Catalog tests simulate metadata and deployment changes. A private loopback HTTP server exercises streaming and binary uploads. The native harness drives a mock CLI through search, selection, progress and SIGTERM cancellation. Keep real replacement, downloads and router changes on a disposable deployment.

## Sources

[CI](../../.github/workflows/ci.yml), [coverage](../../scripts/coverage.sh), [report](../../tests/report.py), [Qt runner](../../tests/qml/run.sh), [native checks](../../tests/run.sh), [installer checks](../../tests/distribution.sh)

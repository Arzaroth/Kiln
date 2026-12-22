# Testing

See [development setup](../../README.md#development) for dependencies. Use a disposable home and a mock command path for any new shell tests.

| Command | Boundary exercised |
| --- | --- |
| `cargo test --workspace --locked` | Catalog fixtures, memory estimates, safe YAML changes, Selvedge payload installation and version checks |
| `cargo build --locked && python3 -m unittest discover -s tests` | Adoption, rollback, CLI, runtime APIs, local HTTP streaming, project and socket checks, concurrent changes to routes and images, service and client isolation |
| `node --test tests/*.mjs` | Actual JavaScript in a V8 context, malformed JSON, identity checks and translations |
| `tests/qml/run.sh` | Qt Quick with shell modules and process responses supplied by fixtures |
| `tests/run.sh` | Installed Omarchy controls and Quickshell with temporary defaults and a simulated CLI |
| `tests/distribution.sh` | Reproducible builds, CLI version, changed widget paths on same-version upgrades, checksum failures, ownership migration, single bar placement across upgrades and downgrades, installation locks and rollback after a bar change |

`scripts/coverage.sh --check` adds covered and measured lines across cargo-llvm-cov, coverage.py, Node V8, Qoverage and Bashcov. CI requires 98%. Only test infrastructure is outside the measurement. Missing source data fails the report. The default prints missed lines per file. Use `--lcov` or `--html` for files under coverage/. Set KILN_COVERAGE_FLOOR to test a stricter local threshold.

Qoverage indexes source using Qt UTF-16 offsets. The test runner escapes supplementary glyphs and restores the position of bound-component pragmas in a temporary instrumented copy. The unmodified Qt run guards against instrumentation changing behavior. The test driver schedules its next step after queued refreshes so a slow frame cannot advance the fixture before the simulated process starts. Each QML component instance may emit a separate counter array for the same file. Sum those arrays by source line before counting coverage.

The coverage runner builds an instrumented executable under a separate Cargo target directory. The Python harness drives that binary with KILN_BIN, a disposable home and simulated commands. Its subprocesses inherit the LLVM profile path. Coverage.py measures only the helpers embedded for execution inside containers.

Service tests use a fake Docker command to exercise CPU and NVIDIA choices, occupied ports, changed projects, duplicate requests, dependency order and failed health checks. The panel tests cover closing during startup and rechecking the settings that were confirmed.

Image tests use a loopback registry for anonymous token requests, pagination, sorting and variant filters. Fake Docker commands exercise failed pulls, retagged images, concurrent stops, failed health checks and recovery after a missing container. The Qt and Omarchy fixtures check selection, cancellation, exact arguments and streamed events. The native harness sends Qt Test key events to an offscreen window to check focus after Cancel, confirmation and the refreshed container identity.

Catalog tests simulate replaced imports, changes to resolved deployment settings and cancellation during Compose recreation. The [cancellation test](../../tests/test_binary.py) waits for a second Strata status request before sending SIGTERM, then verifies that Kiln restores the original Compose file. A private loopback HTTP server exercises streaming and binary uploads. The native harness drives a mock CLI through search, selection, progress and SIGTERM cancellation. Keep real replacement, downloads and router changes on a disposable deployment.

## Branch checks

Run `mise run check` during development. Run `mise run gate` on committed
changes after fetching the target branch. The gate checks for a clean tree
and complete history before starting coverage. Both CI and the local gate
run ShellCheck on the scripts, including the extensionless helpers in
`.repo` and `mise-tasks`. If `origin/HEAD` is missing or points to the wrong target,
set `BASE_REF` to the remote-tracking ref for the PR target branch. For a PR
that targets `master` on `origin`, run
`BASE_REF=origin/master mise run gate`. Use the dependencies listed in the README. On Omarchy, run `tests/run.sh` as well. The native plugin validator checks the whole directory, including hidden files.

The gate fails if the branch has no commits beyond the comparison base.
It also fails if the branch exceeds a file limit in
[reviewers.json](../../.repo/reviewers.json). See
[DEC-20261222-ee0f80](../decisions/DEC-20261222-ee0f80-reviewer-file-limits.md).
On a fork, fetch the upstream target and set `BASE_REF` to that ref.
For a full scan without a branch diff, use `mise run audit`.

PRs check mapped contracts and compare security findings with the merge base.
`mise run audit` checks the full history for secrets and the current tree for
security issues. It also lists source changes since each mapped page was edited.
Review those candidates against the tests before changing the documentation.

## PR comparison

The read-only evidence job runs on relevant changes, including drafts.
The workload is **Parse and filter 100 catalogs of 200 models including Node startup**.
The visual fixture is **Model manager with a simulated local service**. The report compares equal viewports and highlights changed pixels.
The driver compares the unique merge base with the PR head. The artifact keeps
the original base and head IDs and records the merge base as `measured_base`.
Each timed sample has 60 seconds before the driver stops its process group.
CI selects Node 22 from the project tool configuration.

Both revisions run with the same driver. After warm-up, eleven alternating
runs per revision give median and p95 elapsed time and peak resident memory.
Use the CI summary and the bot's `ci-comparison` artifact for investigation.
These measurements neither approve changes nor trigger OCR.

## Sources

- [Workflow](../../.github/workflows/evidence.yml), [paired measurements](../../.repo/evidence.py) and [workload](../../.repo/scenario.py)

[Gate](../../mise-tasks/gate), [project tests](../../.repo/test),
[coverage](../../scripts/coverage.sh), [security workflow](../../.github/workflows/baseline.yml),
[documentation checks](../../.repo/brain.py)

[CI](../../.github/workflows/ci.yml), [coverage](../../scripts/coverage.sh), [report](../../tests/report.py), [Qt runner](../../tests/qml/run.sh), [native checks](../../tests/run.sh), [installer checks](../../tests/distribution.sh)

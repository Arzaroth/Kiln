# DEC-20261218-cdf6b6 Test against simulated commands and temporary homes

**Kind** Rule

**Status** active

**Who** Recorded as a project invariant in the maintainer's commit b57a947. Who proposed it is unknown.

**When** 2026-12-14

**What** Run every suite with simulated commands and a disposable home. The CLI suite links docker, nvidia-smi, the coding clients and Omarchy commands to one fake command, the Qt suite loads stub Quickshell and shell modules, and the native Omarchy suite uses mocked commands and temporary defaults.

**Why** Tests must leave real models, settings and network peers untouched.

**Where** `tests/fake.py` `tests/qml/stubs/**` `tests/qml/run.sh` `tests/shell.qml` `tests/run.sh`

**Tests** `tests/test_binary.py` runs every CLI test with `tests/fake.py` on a temporary PATH and HOME. `tests/qml/drive.qml` drives the panel against the stubs. `tests/run.sh` runs the installed shell with a simulated CLI and omarchy-models.

**Evidence** The invariant in AGENTS.md dates from b57a947 (2026-12-14). Commit 971825f added the isolated Qt and process fixtures and 6f49b26 added the fake command for the native CLI the same day. brain/architecture/testing.md lists the boundary each suite exercises.

**Revisit** When a check needs real downloads or router changes, which brain/architecture/testing.md keeps on a disposable deployment.

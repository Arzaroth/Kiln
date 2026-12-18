# DEC-0101 Enforce the project coverage floor

**Kind** Rule

**Status** active

**Who** The maintainer set the shared 98% target. The original selector of the project threshold is unknown.

**When** 2026-12-14

**What** Keep the project line coverage floor at 98%.

**Why** The shared coverage policy sets this target. The original rationale for the exact percentage is unknown.

**Where** `scripts/coverage.sh` `tests/report.py` `.simplecov`

**Tests** `.repo/test` `.github/workflows/ci.yml`

**Evidence** The [project checks](../architecture/testing.md) describe the gate. Commit cbd9b35 first enforced the 98% combined floor on 2026-12-14, and the handbook added in b57a947 the same day required it. The enforcement file was last edited in 69ccb39 2026-12-14 at the time of this inventory. `.simplecov` sends Bashcov's report for the installer suite to the directory that `scripts/coverage.sh` merges, since cbd9b35 on 2026-12-14.

**Revisit** After measuring a sustained improvement or changing which code the coverage tool instruments.

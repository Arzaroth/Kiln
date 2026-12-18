# DEC-0104 Keep project tools reproducible

**Kind** Rule

**Status** active

**Who** Codex inventoried existing versions. The original selectors of individual versions are unknown.

**When** 2026-12-18

**What** Compare the project tool declarations with the fleet inventory. At adoption the pins were node 22, ruby 3.4, shellcheck 0.11.0.

**Why** Projects share validators but have different build environments. Reviewing version changes explicitly keeps an incidental machine upgrade from changing the build. The reasons for individual historical versions are unknown.

**Where** `.mise.toml` `.github/workflows/release.yml` `tests/requirements.txt`

**Tests** `.repo/lint` `.github/workflows/ci.yml`

**Evidence** The [mise configuration](../../.mise.toml) declares tools. The fleet check in the skills repository compares the declared versions without running project code. Commit 2ad7a92 pinned the coverage tools in `tests/requirements.txt` with hashes on 2026-12-14.

**Revisit** When a compiler or package manager changes, update the fleet inventory and verify the project lockfiles and CI.

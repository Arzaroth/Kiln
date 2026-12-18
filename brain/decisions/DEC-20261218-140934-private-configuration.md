# DEC-20261218-140934 Keep Kiln's private configuration owner-only

**Kind** Rule

**Status** active

**Who** The privacy invariant was recorded in the maintainer's commit f5de61d. Who chose the ownership and mode checks is unknown.

**When** 2026-12-14

**What** Resolve the configuration directory from an absolute HOME, create it with mode 0700 and refuse to use it unless the current user owns it and neither group nor others can write to it.

**Why** The directory holds deployment files, credentials, Modelfiles and workload data, which AGENTS.md requires Kiln to treat as private.

**Where** `crates/kiln-core/src/lib.rs#private_dir` `crates/kiln-core/src/lib.rs#config`

**Tests** `tests/test_binary.py#test_private_directory` rejects an empty or relative HOME and a group-writable directory before anything is written.

**Evidence** Commit a4221e7 created the private directory with mode 0700 on 2026-12-14. Commit 648f0ad added the absolute HOME and ownership checks the same day. The AGENTS.md privacy contract dates from f5de61d.

**Revisit** When Kiln supports a shared or system-wide deployment directory.

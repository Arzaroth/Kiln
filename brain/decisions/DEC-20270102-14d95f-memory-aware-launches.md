# DEC-20270102-14d95f Memory aware launches

**Kind** ADR

**Status** active

**Who** The user asked for resource detection, automatic tuning, disk thrashing warnings, quantization advice and automatic recovery after gaming. The agent chose the signals, thresholds and tuning rules.

**When** 2027-01-02

**What** Read system memory, swap and memory pressure when Launcher refreshes. Read the control group of each running local engine, including limits set by its parents. Warn when an engine uses 90% of a RAM limit, stalls for 10% of the last ten seconds or has 1 GiB in swap. Label each download by where it fits. Auto downloads the largest variant that fits in VRAM plus half of RAM. Auto tuning reuses the fastest benchmark with the same GPU, engine, model and context, then falls back to rules based on installed memory. Gaming off restarts the managed engine that gaming on stopped, with new credentials, if its model files are unchanged. This replaces the explicit restart in DEC-20261230-2f0a4e. The rest of that record stays active. Resume only an engine that was running when gaming started. Refuse to tune a GGUF whose declared limit is below the 8192-token minimum.

**Why** A benchmark with a 25 GiB container limit ran Flash Next at 3.95 tok/s and 22.39 tok/s at 36 GiB. Nothing in Kiln showed the limit. Kernel pressure figures include time spent reading back evicted model pages, so one reading on refresh is enough and a closed panel needs no polling.

**Where** `crates/kiln-core/src/memory.rs` `crates/kiln-core/src/studio/tune.rs` `crates/kiln-core/src/studio.rs#resume_after_game` `crates/kiln-core/src/studio/llama.rs#fitting` `crates/kiln-core/src/stack.rs#gaming` `crates/kiln-core/src/lib.rs` `crates/kiln/src/main.rs` `Studio.qml#autotune` `Models.js#fitRank` `i18n/en.json` `i18n/fr.json` `brain/impact.json`

**Tests** `crates/kiln-core/src/tests.rs` covers limits, pressure, ownership and placement. `tests/test_studio.py` covers tuning and gaming recovery. `tests/models.test.mjs` and `tests/qml/drive.qml` cover variant choice, warnings and tuning in Launcher.

**Evidence** The user approved the work on 2027-01-02 after the Strata comparison described above. [Pressure stall information](https://docs.kernel.org/accounting/psi.html) and [cgroup v2](https://docs.kernel.org/admin-guide/cgroup-v2.html) define the kernel files.

**Revisit** Adjust the thresholds if warnings appear during normal loading. Replace the tuning rules when an engine reports its own memory plan.

**Alternatives** Sampling disk reads over time needs a background process. Changing a deployment limit automatically would edit a user file without review. Estimating cache size for a Basalt pack would depend on a private file format.

**Consequences** Engines on a remote Docker host have no matching local process and show no usage. Labels compare file size with installed memory, so an engine that reads some tables from disk can run a model marked as larger than memory.

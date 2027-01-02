# DEC-20270102-f4abd9 Launcher clarity

**Kind** Rule

**Status** active

**Who** The user asked for live RAM and VRAM per engine, loading progress, an estimated time to the first token, recent and favorite models, one-click profiles and a clear reason for automatic choices, in the same compact panel. The agent chose the sources, wording and order below.

**When** 2027-01-02

**What** Launcher names the engines that hold VRAM beside the RAM row. It attributes GPU memory by matching each process to the control group of a known engine. While an engine loads, progress compares the memory it holds with the size of its files and stops at 99% until the engine answers. The first token estimate scales the prompt speed of a local benchmark to 2,000 tokens and stays hidden without one. Favorites come first in the model list, then the last five models used. Neither changes what Auto selects. Profiles appear as buttons only while a managed engine is stopped. The engine page names the first rule that put the automatic engine ahead. Favorites and recents share the pins file under `@` keys.

**Why** The panel showed totals and results without saying who used the memory, how far a load was or why Auto chose an engine. Measured values avoid invented numbers.

**Where** `Studio.qml` `Models.js#explainChoice` `Models.js#arrange` `ProgressTrack.qml` `crates/kiln-core/src/memory.rs#video` `crates/kiln-core/src/studio/bench.rs#ready` `i18n/en.json` `i18n/fr.json`

**Tests** `tests/qml/drive.qml` covers favorites, recents, profiles, progress and estimates. `tests/models.test.mjs` covers the reasons and order. `tests/test_studio.py` and `crates/kiln-core/src/tests.rs` cover progress and GPU memory ownership.

**Evidence** The user approved the work on 2027-01-02. The pages were rendered offscreen with sample data on that date.

**Revisit** Reconsider the load estimate if an engine reports its own progress.

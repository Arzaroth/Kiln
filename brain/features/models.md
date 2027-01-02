# Local coding models

Only text recipes appear. Installed models remain visible if the catalog drops them. New recipes need an available flag. Omarchy supplies the recommendation. Kiln compares the host RAM requirement with available RAM plus reclaimable GPU memory. For an installed model the engine decides whether it fits. A live memory measurement replaces the estimate when available. The [bar tooltip](runtimes.md#model-memory) uses only live readings.

If there are no installed or available local text rows, the inventory falls back to explicitly unavailable recipes. These rows have no actions. Known GPU capacity limits sort first, followed by other reasons and then unsupported runtimes. The panel displays unknown reasons as bounded plain text. Capacity comes from the catalog reason, while the header shows currently free memory. A refresh with compatible recipes restores the normal list. Tailnet discovery never uses this fallback.

Setup and updates detach through Omarchy. Download progress needs a byte total. A trash icon on removable local rows opens a confirmation for that model. This also works during installation and after a failed download. Tailnet rows have no removal action. Confirming removal of the default displays an extra warning. Run opens the [selected harness](runtimes.md#clients) on a running recipe. Set default selects the local agent and persists the model using Omarchy's default selector.

## Standalone engines

[Loopback Strata and Basalt](runtimes.md#standalone-strata-and-basalt) rows use the endpoint name as their runtime. A known loaded or unloaded state and a matching CLI action enable the memory control. Adapter rows only launch sessions. These endpoints have no file removal or downloaded model picker.

## Compact launcher

Press L in the [panel](../../Manager.qml) to open the [launcher](../../Studio.qml). Auto starts from the [combined model inventory](../../Models.js) and picks a concrete runtime. Selecting an engine manually limits the model list to that engine. Selecting a downloaded Strata row offers [replacement review](../../Manager.qml) through the existing import flow. Only served rows can open clients or run benchmarks. A compatible Basalt build also offers a setup path with a pack picker and tuning controls. Verify installed pack checks the file against the pinned digest and shows the replacement size for a mismatch. A verified download replaces the damaged file only after confirmation. The cursor moves independently of the applied selection. A local console shortcut needs a validated port. A saved custom port opens an external app whose own settings control its provider. With a managed engine running, the primary action becomes a switch. Its review names both models, the linked apps that reconnect and any models it can unload first. API for apps opens the [local gateway](gateway.md). Favorites and recent models reorder the list and never change the automatic pick. The engine page gives the [reason](../../Models.js) for that pick.

[Automatic engine selection](../decisions/DEC-20261231-7ff298-automatic-engine-selection.md) uses the discovered ID, independent of display labels. Matching normalizes separators, known quantization suffixes and the Flash Next and NemoChonk spellings. Unrecognized suffixes, sizes and namespaces remain distinct. OpenAI adapter endpoints stay separate. A pin in `~/.config/kiln/engine-pins.json` names an exact runtime and variant or a managed build and pack. It wins while present in the inventory. Missing choices fall back to Auto. Installed rows outrank setup, then the most recent matching median rate, loaded state, installed build and served state break ties. Benchmark history is optional. [Model tests](../../tests/models.test.mjs) cover family matching, GPU identity and ranking. The [Qt driver](../../tests/qml/drive.qml) covers Auto, manual selection, pinning and removal.

Refresh rescans the [local Basalt directory](../../crates/kiln-core/src/studio/packs.rs) and merges [user additions](../../crates/kiln-core/src/catalog.rs) with the bundled downloads. New packs need no release. See the [catalog format](../../README.md#change-models-without-a-kiln-release). Local-only rows offer engine setup and launch. They have no verification or replacement download. A malformed catalog reports a problem while keeping Stop available. The [launcher tests](../../tests/test_studio.py) exercise refresh, replacement and stale confirmations. Models found through [Add model](add-model.md) join the same list. Delete model files asks first, refuses the running model and keeps GGUF components that another model uses.

The [GGUF catalog](../../crates/kiln-core/src/studio/llama.rs) contributes candidates only for llama.cpp. Auto keeps the same pin when a setup row becomes a running `kiln-llama` row. [Selection tests](../../tests/models.test.mjs) cover this transition. The [Qt driver](../../tests/qml/drive.qml) checks context, port and optional MTP controls. Basalt cache profiles and optimization trials stay specific to Basalt.

Downloads show where they [fit in memory](runtimes.md#memory-and-automatic-tuning). Without an installed or measured variant, Auto picks the largest one that fits in VRAM plus half of RAM.

The Performance menu exposes the [Qwen4 speculative window](runtimes.md#qwen4-verification) for compatible builds. Presets reset it to Auto. Tuning survives installation in the open panel. Successful starts save the profile for the GPU, engine and pack. Restoring a profile uses only supported fields. The [Qt driver](../../tests/qml/drive.qml) covers this sequence.

OpenCode and Pi use the explicit row through [Engine](../../Engine.qml) and leave the saved preference alone. Native recipes and peers stay in their Omarchy views. The launcher shows [dependencies](../architecture/deployment.md#dedicated-chat-apps) separately. Escape leaves a picker, then returns to inventory. The [Qt driver](../../tests/qml/drive.qml) checks switching clients, review order, late replies, the Qwen4 long-context limit and progress. The [comparison fixture](../../.repo/scenario.py) loads the manager on launcher changes, so a QML parsing error also fails the comparison.

## Downloaded Strata models

Strata serves one model at a time. The other variants on disk follow the configured one as **Downloaded** rows. Their play button opens the [replacement review](add-model.md) with the context already set to the largest supported value up to the current one. The confirmation opens once the estimate arrives, with Cancel selected. The review has buttons for the other supported contexts.

`kiln catalog installed --data '{"runtime":"strata"}'` supplies these rows. The lookup loads Strata's own catalog and takes about two seconds, so the open panel runs it once and repeats it only when the service or its model changes or on a refresh. Kiln never loads such a row through the Strata API, which only knows the configured model.

## Sources

[Rows and actions](../../Models.js), [command dispatch](../../Engine.qml), [panel controls](../../Manager.qml), [unit tests](../../tests/models.test.mjs)

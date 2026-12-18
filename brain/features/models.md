# Local coding models

Only text recipes appear. Installed models remain visible if the catalog drops them. New recipes need an available flag. Omarchy supplies the recommendation. Kiln compares the host RAM requirement with available RAM plus reclaimable GPU memory. For an installed model the engine decides whether it fits. A live memory measurement replaces the estimate when available. The [bar tooltip](runtimes.md#model-memory) uses only live readings.

If there are no installed or available local text rows, the inventory falls back to explicitly unavailable recipes. These rows have no actions. Known GPU capacity limits sort first, followed by other reasons and then unsupported runtimes. The panel displays unknown reasons as bounded plain text. Capacity comes from the catalog reason, while the header shows currently free memory. A refresh with compatible recipes restores the normal list. Tailnet discovery never uses this fallback.

Setup and updates detach through Omarchy. Download progress needs a byte total. A trash icon on removable local rows opens a confirmation for that model. This also works during installation and after a failed download. Tailnet rows have no removal action. Confirming removal of the default displays an extra warning. Run opens the [selected harness](runtimes.md#clients) on a running recipe. Set default selects the local agent and persists the model using Omarchy's default selector.

## Sources

[Rows and actions](../../Models.js), [command dispatch](../../Engine.qml), [panel controls](../../Manager.qml), [unit tests](../../tests/models.test.mjs)

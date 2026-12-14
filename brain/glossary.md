# Glossary

- **Service catalog** lists the four supported Compose services and their deployment state. The model catalog lists weights for a running runtime.
- **Recipe** is Omarchy's model and runtime definition. Its ID is the local command target.
- **Peer** is another machine on the tailnet. A paired model has a host/recipe ID.
- **Default** is the model selected when the system's default coding agent is local.
- **In use** identifies measured model memory. Catalog estimates use GiB.
- **Partial readings** means the tooltip totals only the measurements available from local runtimes. Missing values appear as question marks.
- **Recommended** reflects Omarchy's hardware assessment.

- **Kiln update** replaces the CLI and an installed script-managed widget. A service update pulls an image. A model update changes weights.
- **Image variant** is the suffix of a service image tag that selects an accelerator or build, such as `-cuda13`.
- **Image rollback** restores the previous local image for one service. It leaves persistent data unchanged by Kiln. The service itself can change that data at startup.
- **Selvedge** is the Rust library that selects the platform release, caches availability and installs updates.

## Avoid

Avoid calling a recommendation a memory guarantee, a share a pairing, or the default the running model.

## Sources

[English labels](../i18n/en.json), [French labels](../i18n/fr.json), [inventory](../Models.js)

# DEC-20270102-18f69a Engine switching

**Kind** ADR

**Status** active

**Who** The user asked to pick a model and have Kiln unload the previous engine, start the right one, reconnect frontends, keep conversations and roll back a failed load. The agent chose the review contents, the rollback order and the alias rule.

**When** 2027-01-02

**What** A `switch` action replaces the running managed engine after one review. The review token binds the current engine, its model files, its linked apps and the other loaded models. Other models are unloaded only through a separate choice in that review. If the new engine does not load, Kiln tries to reload each model it unloaded and separately restarts the previous engine with its saved request. One failure does not skip the other, and the error names both. Linked apps keep their token, project, secret and volumes. Only their private relay restarts, and only on the Docker daemon that hosts the app. Odysseus may keep sending an earlier model name, which the relay maps to the current model. Gaming mode uses the same path, so a linked app no longer blocks it. An explicit stop still needs linked apps disconnected.

**Why** Stopping, choosing, starting and reconnecting by hand lost the app link each time. Frontends store conversations in their volumes and address one alias, so replacing the relay target keeps them usable.

**Where** `crates/kiln-core/src/studio/switch.rs` `crates/kiln-core/src/studio/front.rs#reconnect` `crates/kiln-core/src/studio.rs#check_launch` `crates/kiln-core/src/studio/llama.rs#plan` `crates/kiln-core/src/clients.rs#complete` `Studio.qml#summary` `i18n/en.json` `i18n/fr.json` `brain/impact.json`

**Tests** `tests/test_studio.py` covers kept tokens, earlier model names, rollback, a broken link, unloading and gaming recovery. `tests/qml/drive.qml` covers the review.

**Evidence** The user approved the work on 2027-01-02. The [relay](../../crates/kiln-core/src/studio/front.rs) already addressed a single alias per app.

**Revisit** Reconsider one managed engine at a time if a GPU can hold two useful models.

**Alternatives** Loading the new engine before stopping the old one needs memory for both. Recreating the app containers would be slower and gains nothing. Moving open coding sessions would silently change a model the user chose explicitly.

**Consequences** Requests end during a switch. Coding sessions expire and must be reopened. If a link fails, the engine keeps running and the app is marked for cleanup.

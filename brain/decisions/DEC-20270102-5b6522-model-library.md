# DEC-20270102-5b6522 Model library

**Kind** Rule

**Status** active

**Who** The user asked to search Hugging Face from Kiln, recognise Basalt, GGUF, adapter, projector and draft files, see fit and disk use before a download, share identical weights and find new models without a Kiln release. The agent chose the file rules, naming, reuse sources and deletion limits.

**When** 2027-01-02

**What** Add model offers the managed engines beside running runtimes. It lists public, ungated repositories by their format tag and only files whose manifest gives a size and SHA-256. Downloads pin the repository commit and are verified. Split GGUF files need every part. The only adapter and the F16 projector come along. Draft and calibration files are recognised and left out. Kiln stores what the user added in `studio/library`, next to the bundled and user catalogs. It reuses a file with the same digest from its own folder, the Hugging Face cache or Ollama through a verified copy. Projectors and adapters are named after their digest so they are stored once. A new model never overwrites a local file. The review quotes a local measurement for a model of similar size and placement and never a predicted speed. Deleting a model needs a review, refuses the running model and keeps components another model uses.

**Why** Each new model needed a Kiln release or a hand-written digest. Copying known files saves large downloads. A predicted speed would be a guess, while a nearby measurement is a fact about this machine.

**Where** `crates/kiln-core/src/studio/library.rs` `crates/kiln-core/src/acquire.rs#managed` `crates/kiln-core/src/studio/llama.rs#exclusive` `crates/kiln-core/src/studio/packs.rs#downloads` `crates/kiln-core/src/studio.rs#fetch` `AddModel.qml#title` `Studio.qml#summary` `i18n/en.json` `i18n/fr.json` `brain/impact.json`

**Tests** `tests/test_studio.py` covers search, grouping, reuse, name clashes, disk limits, measurements and deletion. `tests/qml/drive.qml` covers the widget.

**Evidence** The user approved the work on 2027-01-02. The Hugging Face API returned the `basalt` tag, file sizes and digests on that date.

**Revisit** Reconsider draft files when a managed engine accepts a separate draft model.

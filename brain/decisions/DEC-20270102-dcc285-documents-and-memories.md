# DEC-20270102-dcc285 Documents and memories

**Kind** Rule

**Status** active

**Who** The user asked for memory that persists across models and for local document search in every app. The agent chose the separate model name, file types, limits and threshold.

**When** 2027-01-02

**What** `kiln/knowledge` makes the automatic choice of `kiln/auto` and puts matching passages and all memories in front of the last user message. No other model name changes a request. The user adds each folder and memory through a review. Kiln refuses hidden folders, the home folder and its parents, and skips hidden files and symbolic links. It compares each path with its real path before every read, so replacing an added folder with a link exposes nothing. A refresh drops the old passages of every changed file, so text you removed cannot reach a model when the new version is unreadable. Such files are counted in the list. The index keeps each passage with 512 of the 1,024 embedding numbers, one byte each. Passages below a similarity of 0.52 are left out and at most six are used. Changed files are read again in the background at most every ten minutes, only after a `kiln/knowledge` request. Removing a folder deletes its passages at once. `--data -` reads a request from standard input, and Launcher always uses it.

**Why** A separate name lets the user decide per app whether private files reach a model, and keeps coding sessions unchanged. Automatic choice already skips endpoints that could proxy a remote service. Passages near the question leave the earlier conversation intact, so engines can reuse its cache. Here, related questions scored 0.59 or more and unrelated ones 0.51 or less. Memories come only from the user, so a document or an app cannot plant one. Any local account can read process arguments, so memories and questions stay out of them.

**Where** `crates/kiln-core/src/knowledge.rs` holds the index, retrieval and commands. `crates/kiln-core/src/gateway.rs#complete` adds the passages and `crates/kiln-core/src/gateway/abilities.rs#embed` computes vectors. `crates/kiln-core/src/studio.rs` reviews changes, `crates/kiln/src/main.rs` and `crates/kiln-core/src/lib.rs` expose the command and `Studio.qml#menu` shows the page. `crates/kiln-core/Cargo.toml` and `Cargo.lock` add base64. `i18n/en.json` and `i18n/fr.json` hold the labels.

**Tests** `tests/test_knowledge.py` covers folder checks, skipped files, refresh, removal, folders replaced by links, unreadable files, failures and which requests receive passages. `tests/test_abilities.py` simulates the embedding model. `tests/qml/drive.qml` covers the page and checks that a memory stays off the command line, with `tests/qml/stubs/Quickshell/Io/Process.qml` standing in for the process. `tests/test_binary.py` can send a request the same way.

**Evidence** User request in the Kiln session on 2027-01-02. Scores from 13 English documents and a small set of English and French questions with Qwen3 Embedding 0.6B the same day.

**Revisit** Measure the threshold again if the embedding model changes, or if larger collections return weak passages.

# DEC-20270102-1c3372 Local gateway

**Kind** ADR

**Status** active

**Who** The user asked for one `kiln/auto` endpoint that picks a model per request, learns preferences, counts the cost of switching and has no fixed assignments. The agent chose the scoring, the learning signals, the service and the limits below.

**When** 2027-01-02

**What** An optional user service listens on loopback with a persistent key and the OpenAI chat and model list endpoints. `kiln/auto` ranks local models for each request. The score combines how long an answer should take on this machine, including loading, with what Kiln learned for that kind of request. Kinds come from the request alone: chat, code, tools, long input and images. No model name or family appears in the rules. Kiln learns speed from answers and local benchmarks, preference from explicit model choices, repeated questions and `kiln gateway prefer` or `avoid`, and reliability from failures. A conversation tends to stay on its model. A failed model is skipped for the next best, at most three per request. Replacing the managed engine needs a separate setting, off by default, and waits for answers in progress. Generic OpenAI endpoints can proxy a remote service, so automatic choice skips them. Kiln stores counts, speeds and the last model and reason. It never stores or logs messages.

**Why** Apps each needed their own address and model name. A table of models per task goes stale with every release, while measurements and choices come from the user's own machine.

**Where** `crates/kiln-core/src/gateway.rs` `crates/kiln-core/src/gateway/learn.rs` `crates/kiln-core/src/lib.rs` `crates/kiln-core/src/studio/switch.rs#activate` `crates/kiln-core/src/studio.rs#remember` `crates/kiln/src/main.rs` `Studio.qml#manageApi` `i18n/en.json` `i18n/fr.json` `brain/impact.json` `Cargo.toml`

**Tests** `tests/test_gateway.py` with the simulated commands of `tests/test_studio.py` covers access, routing, failures, learning, privacy and switching. `crates/kiln-core/src/tests.rs` covers ranking and request kinds. `tests/qml/drive.qml` covers the Launcher page.

**Evidence** The user approved the work on 2027-01-02. [Coding sessions](../../crates/kiln-core/src/clients.rs) keep their own temporary bridge to one explicit model.

**Revisit** Reconsider the request kinds if learned choices differ widely within one kind.

**Alternatives** LiteLLM routes by fixed aliases and may fall back to a cloud provider. A classifier model would add latency and memory to each request. Widening the coding session bridge would break its one model guarantee.

**Consequences** Any program of this user that can read the key can use every local model. Automatic switching ends open sessions on the replaced engine. The first choices are guesses until Kiln has measured answers.

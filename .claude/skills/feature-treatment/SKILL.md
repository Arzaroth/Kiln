---
name: feature-treatment
description: Review and ship a Kiln feature branch through validation, documentation, Forgejo and the GitHub mirror. Use when asked for feature treatment or to take a branch through merge.
---

# Feature treatment

Identify the branch with `wt list` and work in its existing checkout. Fetch origin. Rebase unpublished work on origin/master. Preserve pushed review history. Verify `git diff --name-only origin/master..HEAD | wc -l` is at most 149, splitting larger changes by subsystem.

## Review

Read [project invariants](../../../CLAUDE.md) and inspect the whole diff. Review these failure modes independently.

- Check deployment identity, secret handling, provider isolation, GPU transitions and rollback. Exercise clients against a temporary local HTTP server.
- Check native command flags against the target Omarchy version. Look for writes bypassing the engine.
- Check recipe, DNS and host validation, argument boundaries, plain text labels and separation of local and remote operations.
- Exercise stale selections, changed hosts, cancellation, concurrent clicks and failures. Check that removal still requires confirmation and defaults to Cancel.
- Inspect QML bindings, keyboard selection, polling after close and refresh ordering.
- Compare translation placeholders and verify new rows and actions on both tabs.
- Check upgrades, rollback and checksums with fake commands. Keep setup and sharing tests away from real machines.
- Look for duplication and test gaps. Prefer a single action policy in Models.js.

Verify each finding. Commit confirmed fixes as new layers. Use the `brain` skill and update Unreleased.

## Gate and delivery

```bash
git diff --check origin/master...HEAD
shellcheck scripts/*.sh tests/*.sh tests/qml/*.sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo build --locked
cargo test --workspace --locked
python3 -m unittest discover -s tests
node --test tests/*.mjs
tests/qml/run.sh
scripts/coverage.sh --check
tests/run.sh
git diff --name-only origin/master..HEAD | wc -l
```

The native suite needs Omarchy. Use the dedicated AGENT output on shared desktops. Require 98% combined line coverage and at most 149 changed files.

For an authorized delivery, push only to origin. Verify the GitHub mirror matches. Coordinate the shared review slot before opening a PR on Arzaroth/Kiln. Follow checks and review through approval. Merge locally into master and push to Forgejo so both hosts converge. Use the `release` skill for an authorized release. Remove a clean, finished worktree with `wt remove`.

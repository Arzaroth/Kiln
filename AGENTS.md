# Kiln

Start at [brain/BRAIN.md](brain/BRAIN.md) and follow the relevant topic.
Use `mise run why -- <path-or-symbol>` before changing a rule. Record who
decided what, when, where and why in the [register](brain/decisions/README.md).
Distinguish agent defaults from user requirements. Use an ADR for architecture
or costly reversals. Follow the [brain skill](.claude/skills/brain/SKILL.md)
and use `mise run decision new <slug>` for a rule or append `--adr` for an ADR.
Keep existing IDs. List records with `mise run decision index` without editing the index.

## Contracts

- Treat user deployment files, credentials, Modelfiles and workload data as private. Ship only generic templates. Never log resolved Compose configuration or chat bodies.
- Use Compose service identities for containers and validate model targets before mutation. Keep adoption free of service restarts and downloads. Never delete volumes on an update.
- Keep coding sessions on explicit runtime endpoints. Never turn a routed alias into a local model. Restrict the session bridge to loopback, one model, a temporary token and chat completions.
- For native recipes, Omarchy owns model files, services, shares, SSH pairing and defaults. Use its native commands and never write engine state directly.
- Keep catalog and peer text plain. Validate recipe IDs and host names and pass arguments as arrays. Local management commands never target peers.
- Confirm setup, update, removal, sharing and pairing. Recheck the target and current actions at confirmation time. Keep Cancel first.
- Keep queries on demand. A closed panel does no periodic polling. A detached Omarchy job can outlive the panel.
- Test against simulated commands and temporary homes. Keep real models, settings and network peers untouched.
- Keep the [widget module name and IPC target](Widget.qml) equal to the [manifest ID](manifest.json). Preserve existing installs when the ID changes. Keep English and French keys and placeholders in sync.

## Completion

- Preserve layered commits with bracketed branch subjects.
  Keep each branch within the [reviewer file limits](.repo/reviewers.json).
- Correct affected brain pages in the same branch. Cite implementation and tests.
  Maintain [contract paths](brain/impact.json). For an unchanged mapped page,
  explain why in a commit body with `Brain-unchanged: path.md | reason`.
- Update [Unreleased](CHANGELOG.md) for user-visible changes.
- Run `mise run check` while editing and `mise run gate` on committed work.
  Keep the 98% line coverage gate green.
  Use `mise run audit` for full history, dependency and documentation checks.
- Use the shared `babysit-pr` skill and a topic branch for every change.
  Open a PR on the GitHub mirror and make it ready for hosted OCR.
  Coordinate shared review slots. Never land a draft or push work directly
  to master. Publish only the verified PR integration to the primary.
- Require the publisher's matching `OCR / review` report on the reviewed
  SHA. Inspect scope, exclusions and findings. Require current CI and
  `OCR / baseline` on the final head. Neither proves model review.
- The two-attempt limit covers OCR across the PR, including failures.
  A corrective push can cause an automatic CodeRabbit reaction. Respect
  its shared slot and push without asking again when delivery is authorized.
  Keep fixing verified defects after the last delta, especially High and
  Critical findings from any reviewer. Coordinate one batch per head,
  add regression evidence, run the gate and push the branch without asking
  for another review. Recheck earlier findings and the full corrective diff
  from the last reviewed SHA. Never waive required checks or approvals.
  After a confirmed final review, verify fix-only commits directly and
  report both SHAs. A missing verdict never proves exhaustion.
  Only push to origin. Use [release](.claude/skills/release/SKILL.md) for releases.

Preserve the Forgejo-first merge and tag flow. Check the GitHub mirror and
run the native Omarchy suite on a disposable deployment before release.

---
name: release
description: Publish a Kiln version through a Forgejo tag mirrored to GitHub Releases. Use when asked to cut a release or publish an archive.
---

# Release Kiln

1. Confirm the release scope and coordinate a single version with other maintainers. Use a clean Worktrunk release branch based on the latest `origin/master`. Check [the roadmap](../../../ROADMAP.md) and [open tasks](../../../TODO.md) for first-release validation.
2. Review changes since the last tag. Set the workspace version in Cargo.toml and the version in manifest.json, refresh Cargo.lock, keeping the plugin ID stable. Move Unreleased notes to a dated `## [X.Y.Z] - YYYY-MM-DD` heading. Keep an empty Unreleased heading. Check the README status and update the guide through the `brain` skill.
3. Commit version and notes under `[<branch>] chore(release): X.Y.Z`, with `Decision: DEC-20261219-034bbe` and `Brain-unchanged: brain/architecture/distribution.md | Only the version changed` in the body, or the decision and brain checks fail. [That record](../../../brain/decisions/DEC-20261219-034bbe-release-bump-files.md) lists every file a bump edits; a file that starts carrying the version joins it in the same branch.
4. Run the full `BASE_REF=origin/master mise run gate` check including native tests and 98% coverage. Build with `scripts/package.sh`, run `(cd dist && sha256sum -c SHA256SUMS)`, and inspect the archive. Check the version and notes match the intended tag. Use babysit-pr to push the release branch to origin and open a ready PR on the GitHub mirror. Wait for CI, hosted OCR and required approvals. Integrate under AGENTS.md and verify the resulting master on both hosts. Check the integrated version and changelog before tagging that exact SHA.
5. Create an annotated tag `vX.Y.Z` at that SHA and push that tag to origin. Verify the mirrored tag. The Release workflow runs CI, verifies the version, extracts the notes, builds both native Linux archives and publishes them with SHA256SUMS.
6. Verify both archives and SHA256SUMS on the GitHub release. Download them to a temporary directory, check the hash and inspect the contents. Report the release URL and any failed verification. Never move a published tag.

# DEC-20261219-034bbe Release bump files

**Kind** Rule

**Status** active

**Who** The maintainer, while rolling out decision coverage.

**When** 2026-12-19

**What** A release bump edits the version in exactly three files: the workspace manifest, the lockfile and the plugin manifest.json, keeping the plugin ID. The changelog is narrative and needs no record. The plugin manifest is mapped to the distribution page, so the release commit also says that page is unchanged. The release commit ends with a Decision line naming this record. A file that starts carrying the version joins this record and the release skill in the same branch.

**Why** A version bump changes no rule in the files it edits, yet the decision check asks every changed file for a record or a reason. Listing the bumped files once lets the release commit explain all of them with a single Decision line naming this record, and keeps the release skill and the check reading the same list.

**Where** `Cargo.toml` `Cargo.lock` `manifest.json` `.claude/skills/release/SKILL.md`

**Tests** `.github/workflows/release.yml` refuses a tag that differs from the manifest.json version. `.repo/decisions.py` refuses a release commit that edits a file missing here.

**Evidence** The release skill names these files. A simulated bump on 2026-12-19 failed the decision check on all three and the brain check on the distribution page.

**Revisit** If the version comes to live in a single file the others derive from at build time.

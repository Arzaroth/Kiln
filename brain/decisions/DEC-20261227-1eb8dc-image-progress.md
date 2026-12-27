# DEC-20261227-1eb8dc Image progress

**Kind** Rule

**Status** active

**Who** The maintainer reported the sparse LiteLLM update panel. The agent chose to reuse the model activity bar and show the confirmed tags.

**When** 2026-12-27

**What** Size the image panel to its contents outside confirmation. Show the source and confirmed target tags during an update or rollback. Animate the shared track while the job runs with the panel open, including batch updates.

**Why** The confirmation minimum height spread three rows across the panel during a pull. The installed tag alone obscured the selected version. The CLI reports stages without byte counts, so the bar can indicate activity but cannot measure download progress.

**Where** `ImageUpdates.qml#apply` `ProgressTrack.qml` `qmldir`

**Tests** `tests/qml/drive.qml` covers panel height, changing offers, hiding and reopening the panel, rollback, batch activity and termination.

**Evidence** The reported screenshot showed an installed image and a fetching message separated by large gaps. [DEC-20261226-d57d45](DEC-20261226-d57d45-dialog-layout.md) established the model progress behavior.

**Revisit** When the image updater reports byte counts or the shell changes how it sizes confirmation dialogs.

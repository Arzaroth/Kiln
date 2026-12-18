# DEC-0105 Show update and removal actions in the panel

**Kind** Rule

**Status** superseded

**Who** The user requested visible update and model removal controls. Codex chose the header button, release banner and per-row trash icon.

**When** 2026-12-18

**What** Offer an explicit update check and show the available version with its update action or external installation instructions. Offer removal only on local rows that already support it. Keep confirmation and default to Cancel.

**Why** Users can find the actions without knowing shortcuts. Checking on demand avoids background requests, and confirming the selected target protects against deleting the wrong model.

**Where** `Manager.qml`, `i18n/en.json`, `i18n/fr.json`

**Tests** `tests/qml/drive.qml`, `tests/qml/stubs/qs/Ui/Button.qml`

**Evidence** [Panel request and implementation](https://github.com/Arzaroth/Kiln/pull/3), [model controls](../features/models.md) and [release checks](../architecture/distribution.md).

**Revisit** When another provider supports local removal or installation ownership changes.

# DEC-20261218-6573b3 Show Update only when a release is available

**Kind** Rule

**Status** active

**Supersedes** DEC-0105

**Who** The user requested an update action only for newer versions. Codex retained the version label and keyboard shortcut for manual checks.

**When** 2026-12-18

**What** Clicking the version or pressing u checks for a release. Show Update in the banner only for an available release Kiln can install. Show external installation instructions when appropriate. Keep confirmed removal on eligible local rows with Cancel selected.

**Why** A permanent download button suggested an update was available even when the widget was current.

**Where** `Manager.qml`, `i18n/en.json`, `i18n/fr.json`

**Tests** `tests/qml/drive.qml`, `tests/qml/stubs/qs/Ui/Button.qml`

**Evidence** The user reported the always-visible header control added in [the panel change](https://github.com/Arzaroth/Kiln/pull/3). See [release checks](../architecture/overview.md).

**Revisit** If users cannot discover manual checks or if installation ownership changes.

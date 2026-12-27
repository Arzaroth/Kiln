# DEC-20261226-d57d45 Dialog layout

**Kind** Rule

**Status** active

**Who** The maintainer reported the broken replacement screens. The agent chose the short labels, the page height rule and the activity bar.

**When** 2026-12-26

**What** Labels on confirmation buttons have at most 13 characters in every language. A longer action name gets a separate short label for the dialog. The installation progress and result pages shrink to their content. The progress page shows a moving bar until the job reports a percentage, and the bar stops while the panel is closed.

**Why** The confirmation dialog in the Omarchy shell draws every button 88 units wide and lets longer text spill out. In French the replacement label covered Cancel. The progress page kept the minimum height that the dialog needs on the review page, and a Strata replacement can load for more than a minute without a percentage, so the page looked stuck.

**Where** `AddModel.qml` `ProgressTrack.qml` `AddService.qml` `i18n/en.json` `i18n/fr.json`

**Tests** `tests/models.test.mjs` checks the length of every confirmation label in both catalogs. `tests/qml/drive.qml` covers the short label, the page height, the moving bar and the reported percentage.

**Evidence** Offscreen renders with the Omarchy shell components reproduced both screens on Kiln 1.10.0 and showed them fixed in English and French.

**Revisit** If the Omarchy dialog sizes its buttons to their text.

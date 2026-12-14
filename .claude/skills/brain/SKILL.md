---
name: brain
description: Navigate and maintain Kiln's architecture, model workflows, terminology and decisions. Use when explaining the plugin or updating documentation after changes.
---

# Kiln documentation

Start with [the guide](../../../brain/BRAIN.md). Follow its question table to the relevant leaf, then read the linked implementation and tests. Verify shell interfaces against the supported Omarchy installation when available. Describe any discrepancy and update the outdated document.

After a change, follow the applicable paths.

- Update runtime notes for changes to IPC, polling, file watches, serialized jobs or confirmations.
- Update the models and sharing pages for new JSON fields, row actions, memory calculations or target identities. Check the README controls and both translations.
- Update testing and distribution when a harness, archive, installer or CI contract changes.
- Record enduring choices in the next numbered decision and define new domain terms in the glossary.
- Link new leaves from the section index and question table. End leaves with Sources and check every relative link.
- Move completed roadmap tasks and add user-visible changes to the Unreleased changelog section.

Keep documentation in its own commit with the current branch prefix.

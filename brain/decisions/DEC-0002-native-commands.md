# DEC-0002 Native commands

**Kind** ADR

**Status** active

**Who** Recorded in the original register in the maintainer's commit b57a947. Who proposed it is unknown.

**When** 2026-12-14

**What** For native recipes use Omarchy's own commands and shared shell controls. Omarchy owns lifecycle, networking, model files, services, shares, SSH pairing and defaults, and Kiln never writes engine state directly.

**Why** Omarchy owns lifecycle and networking. An independent panel can use the same commands and shared shell controls even if the built-in Agents widget is disabled.

**Where** `Models.js#command` `Engine.qml#Query` `Engine.qml#startJob`

**Tests** `tests/models.test.mjs` checks that actions target a single recipe in its current state and that sharing never targets a peer. `tests/run.sh` loads the panel in the installed Omarchy shell from `tests/shell.qml` with a simulated omarchy-models command.

**Evidence** Original register entry 0002 (b57a947, 2026-12-14), which notes that upstream plugin sources were consulted during development. The same commit added the native ownership invariant now kept in AGENTS.md. The retired register cited `Models.js` as the command boundary.

**Revisit** When Omarchy changes its model commands or exposes them through IPC.

**Alternatives** The entry implies that depending on the built-in Agents widget was set aside. No other options are recorded.

**Consequences** Kiln offers only the native actions Omarchy's commands support. A detached Omarchy job can outlive the panel.

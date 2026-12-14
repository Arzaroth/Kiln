# Decisions

## 0001 - Kiln

A kiln is a place to warm something up. The name describes bringing a local model into memory. Keep the existing plugin ID stable for IPC and bar placement.

## 0002 - Native commands

Omarchy owns lifecycle and networking. An independent panel can use the same commands and shared shell controls even if the built-in Agents widget is disabled. Upstream plugin sources were consulted during development.

## 0003 - Ship source directly

QML and its JavaScript helper load directly from the repository. This supports native plugin installation and loading the widget without compiling it.

## 0004 - Keep deployment state independent of the bar

The standalone CLI works without a graphical shell. The bar is one client. Retain the adopted Compose project name so its volumes, network and service labels survive. A private profile can change display names and estimated budgets without publishing workload data.

## 0005 - Keep coding sessions separate from routing

An alias may have remote fallbacks. The session bridge connects to one chosen runtime for the lifetime of the client. Open WebUI and other existing applications retain their routing policy.

## 0006 - Give each installed widget build its own component URLs

A running Quickshell can reuse compiled QML after the installer replaces a file. Omarchy can also reuse the registered widget when its entry point stays the same. The [installer](../scripts/install.sh) changes the directory of the whole module whenever its contents change. This keeps the plugin ID and placement stable and allows upgrades between builds of the same version.

## 0007 - Estimate capacity from the selected artifact

Use [model metadata](../crates/kiln-core/src/catalog.rs) and [local capacity](../crates/kiln-core/src/fit.rs) to explain an estimate at a particular context. Keep the assumptions visible. A new model can appear through its runtime's catalog without a Kiln release, a separate fit database or another executable.

## 0008 - Ship a Rust executable and update the installed components together

Use a Rust workspace so the CLI can share Selvedge's release selection, cache, ownership checks and desktop installation support. Keep the widget usable from a direct Git checkout. Package its staged module with each platform binary. A user initiates network checks and confirms upgrades. The host needs no interpreter for model management. The private network and Strata catalog still rely on the interpreters and libraries inside the existing containers.

## 0009 - Sample model memory on hover

Request a snapshot when the user hovers over the bar icon. Keep the bar compact and avoid background runtime queries while the panel is closed. Use only model allocations or identified inference processes. Keep unknown values visible so users can distinguish an incomplete reading from an idle runtime.

## 0010 - Deploy missing services explicitly

Keep the service catalog aligned with the bundled Compose template and the four managed service identities. Review the selected service and any missing router together. Only edit a template that can be reproduced exactly. Existing custom definitions stay under the operator's control. Retain partial deployments for inspection and retry.

## 0011 - Review image updates per service

Keep registry checks independent of Kiln releases. Query only the four supported public repositories for explicit service versions. Preserve the variant and major version, and require confirmation before changing a service. Preserve existing volumes. A previous local image can restore a version, while application data may need a separate backup. Leave the rollback decision with the operator.

## 0012 - Stop a batch at the first failed service

Review the exact list once and reuse each service's image checks and recovery path. Finish one health check before restarting another service. Keep successful updates in place so the operator can decide which services to restore after a failure. Reverting an image cannot undo a data migration.

## Sources

[Plugin identity](../manifest.json), [command boundary](../Models.js), [archive](../scripts/package.sh)

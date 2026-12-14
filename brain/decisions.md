# Decisions

## 0001 - Kiln

A kiln is a place to warm something up. The name describes bringing a local model into memory. Keep the existing plugin ID stable for IPC and bar placement.

## 0002 - Native commands

Omarchy owns lifecycle and networking. An independent panel can use the same commands and shared shell controls even if the built-in Agents widget is disabled. Upstream plugin sources were consulted during development.

## 0003 - Ship source directly

QML and its JavaScript helper load directly from the repository. This supports native plugin installation and a small, reproducible release archive without a runtime build step.

## Sources

[Plugin identity](../manifest.json), [command boundary](../Models.js), [archive](../scripts/package.sh)

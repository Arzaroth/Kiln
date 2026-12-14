# Sharing and pairing

The Tailnet tab asks Omarchy for shared models. A running local model can be shared when the network reports that sharing is available. An existing share can be withdrawn after the model stops.

A peer row must match the host and recipe in the network result. Pair uses the DNS name and recipe as separate arguments. The confirmation shows both. Omarchy handles SSH and trust. Launch and default selection use the paired host/recipe ID. Peer rows cannot issue local lifecycle commands.

## Sources

[Network validation](../../Models.js), [confirmation](../../Engine.qml), [pairing notes](../../README.md#tailnet), [native fixture](../../tests/shell.qml)

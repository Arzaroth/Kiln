# Kiln

## Platform

Native Linux bar panel for Omarchy, built with Qt Quick and a Rust CLI.

## Users and purpose

Developers running local AI on their workstation need to choose a model, its engine and a client, see what consumes memory and compare how configurations perform. Keep setup and benchmarks in the same compact panel as launch.

## Constraints

Keep keyboard access, English and French, explicit runtime identities, on-demand queries, confirmation before changes and local ownership of deployments. Omarchy owns native recipes. The bar must work when a runtime or the CLI is absent.

## Evidence

The runtime contracts and test harness are described in [the field guide](brain/BRAIN.md). Use observed timings and memory readings, and flag unknowns.

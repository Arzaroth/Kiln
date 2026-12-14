# Private deployment

Kiln uses the current Docker context. Check it before adoption or a service operation. Only use trusted deployment files. Kiln ignores one-off Compose jobs and rejects ambiguous service matches. The core installer and plugin installer leave the deployment untouched.

## Existing project

Back up the existing configuration, credentials and persistent data. From any directory run `kiln adopt /absolute/path/to/stack`. The deployment needs an explicit Compose project name, a compose.yaml and a compatible subset of the services ollama, strata, litellm and open-webui. The only supported bind source is the sibling litellm.yaml. The project and Kiln configuration must share a filesystem.

Kiln compares the resolved Compose configuration before and after staging, accounting for the bind path. It keeps file inodes through hard links, then replaces original files with compatibility symlinks. Docker keeps the running containers, their network, mounts and project name. Adoption has no start, stop, pull or volume removal step.

The source of truth becomes `~/.config/kiln/stack`. Back up this directory and the Docker volumes. Include profiles.json and models/ if present. Keep the old compatibility links for old commands and existing container paths. Editing a mounted file by atomic replacement can leave a running container reading the previous inode. Schedule a deliberate redeploy to pick up such changes.

To reverse adoption, verify each original link still points to the corresponding managed file. Restore each regular file at the original location from the managed copy, keeping the same inode for active mounts. Verify Compose configuration and clients before retiring the Kiln copy. Keep the original backup until verified.

## Fresh project

`kiln init` generates private keys and a template with no cloud fallbacks. Check ports, GPU access, image tags and available space before deploying. It publishes only Open WebUI on loopback. Ollama starts with standard container access. Configure a GPU device for Ollama if required by the host. Strata's template targets an NVIDIA GPU and can download large weights when first started.

The CLI creates services from the bundled template. The Services tab lists containers that already exist. Deploy individual services in order, waiting for readiness with `kiln list`. These commands can download images. The first two provide Ollama and the private network connection Kiln uses for discovery. The last adds the optional web interface on localhost port 8080.

```bash
kiln deploy ollama --apply
kiln deploy litellm --apply
kiln deploy open-webui --apply
```

Use `kiln deploy strata --apply` only when ready for that runtime. Edit the image tag in compose.yaml and run `kiln update SERVICE --apply` to pull the configured image and reconcile that service. Updates can recreate it. The CLI passes `--no-deps` to leave other services alone.

## Routing

Edit private aliases, credentials and fallback policy in the managed litellm.yaml and .env. Apply changes deliberately to the affected service. `kiln routes` reads the file and reports model IDs and explicit fallbacks for visible aliases. It is not a live routing trace. Neither the bar nor the CLI lists credentials. Check all providers and policy rules when privacy matters.

## Sources

[Stack operations](../../crates/kiln-core/src/stack.rs), [commands](../../crates/kiln/src/main.rs), [Compose template](../../crates/kiln-core/templates/compose.yaml), [router template](../../crates/kiln-core/templates/litellm.yaml), [adoption tests](../../tests/test_binary.py)

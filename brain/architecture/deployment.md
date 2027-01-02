# Private deployment

Kiln uses the current Docker context. Check it before adoption or a service operation. Only use trusted deployment files. Kiln ignores one-off Compose jobs and rejects ambiguous service matches. The core installer and plugin installer leave the deployment untouched.

## Existing project

Back up the existing configuration, credentials and persistent data. From any directory run `kiln adopt /absolute/path/to/stack`. The deployment needs an explicit Compose project name, a compose.yaml and a compatible subset of the services ollama, strata, litellm and open-webui. The only supported bind source is the sibling litellm.yaml. The project and Kiln configuration must share a filesystem.

Kiln compares the resolved Compose configuration before and after staging, accounting for the bind path. It keeps file inodes through hard links, then replaces original files with compatibility symlinks. Docker keeps the running containers, their network, mounts and project name. Adoption has no start, stop, pull or volume removal step.

The source of truth becomes `~/.config/kiln/stack`. Back up this directory and the Docker volumes. Include profiles.json and models/ if present. Keep the old compatibility links for old commands and existing container paths. Editing a mounted file by atomic replacement can leave a running container reading the previous inode. Schedule a deliberate redeploy to pick up such changes.

To reverse adoption, verify each original link still points to the corresponding managed file. Restore each regular file at the original location from the managed copy, keeping the same inode for active mounts. Verify Compose configuration and clients before retiring the Kiln copy. Keep the original backup until verified.

## Service catalog

Install Docker and Compose v2 with access to a local Unix socket. Select **+ Add service** or press **s** even if the Services tab has never appeared. The catalog checks the Docker daemon, Compose, host RAM and available NVIDIA VRAM. It also checks whether Docker advertises the NVIDIA CDI device. A GPU visible to the host may still be inaccessible to containers. Older Docker versions without device reporting can still deploy CPU services. If the stack specifies NVIDIA, choose CPU explicitly to switch. If the device query fails, check `docker info` and CDI support, then retry.

Setup uses the reviewed local Docker socket through startup and health checks. Clear a conflicting `COMPOSE_PROJECT_NAME` before using the catalog. If the daemon, resolved project, credentials or routes change while you are reviewing a service, refresh the catalog and review the new settings.

Use the arrow keys to browse, Tab to focus controls and Enter to review. Cancel is selected first. A first deployment writes the private template and keys only after confirmation. A conflicting Docker project named kiln blocks first setup. Use the existing project instructions above if you already have a compatible stack.

| Service | Choices in the bundled template |
| --- | --- |
| Ollama | CPU by default or NVIDIA when Docker advertises `nvidia.com/gpu=all`. Download weights separately with **+ Add model**. |
| Strata | NVIDIA CDI and an 8k, 32k or 128k context. Choose Qwen3.8 Flash Next IQ2_XS, Qwen4 35B Compact or a [local catalog addition](../../README.md#change-models-without-a-kiln-release) before startup downloads the model. |
| LiteLLM | Private router with generated credentials. Kiln includes it in the review when a service needs it and it is missing. |
| Open WebUI | Loopback port from 1024 through 65535, default 8080. Open it from Services after startup. |

Kiln edits only recognized versions of its own template. It saves the previous file as `compose.yaml.kiln-backup` before changing it. For custom projects the catalog uses the existing definitions and disables configuration controls. Check the image, device access and port exposure in the project before confirming. Undeclared services require a Compose definition. Stopped containers must be started from Services.

On a fresh deployment with Strata first, selecting Qwen4 creates the `qwen4-35b` LiteLLM route to `qwen4-35b-a3b-compact`. Adding Strata to an existing project keeps its routes. Check them before using WebUI. Direct OpenCode and Pi sessions use the discovered ID. The [service request](../../crates/kiln-core/src/services.rs) accepts a catalog `model` ID or the legacy `qwen4` flag only for template Strata. Omitting both keeps the current selection. User additions bind the family and variant to a distinct [preset](../../crates/kiln-core/src/reconfigure.rs). A fresh deployment uses the additional model ID as its route name. Keep the matching entry to retain template editing. The [deployment tests](../../tests/test_binary.py) check round trips, duplicate presets and stale catalog tokens.

The panel reports configuration, image fetch, container startup and health checks for each service. Choose **Hide** to close the panel while the job runs. The job waits up to three minutes for Docker health after startup, or thirty minutes for Strata. **Running** means the image supplies no health check. **Healthy** means Docker reports a passing check. Neither guarantees a successful model response.

On failure, completed steps remain in place, including the configuration, downloaded images and any started router. Check Services and the Docker logs. Retry refreshes the catalog so the next attempt targets only missing services. Kiln does not delete containers or volumes during this workflow.

## Fresh project

`kiln init` generates private keys and a template with no cloud fallbacks. Check ports, GPU access, image tags and available space before deploying. It publishes only Open WebUI on loopback. Ollama starts with standard container access. Configure a GPU device for Ollama if required by the host. Strata's template targets an NVIDIA GPU and can download large weights when first started.

The CLI creates services from the bundled template. The Services tab lists containers that already exist. Deploy individual services in order, waiting for readiness with `kiln list`. These commands can download images. The first two provide Ollama and the private network connection Kiln uses for discovery. The last adds the optional web interface on localhost port 8080.

```bash
kiln deploy ollama --apply
kiln deploy litellm --apply
kiln deploy open-webui --apply
```

Use `kiln deploy strata --apply` only when ready for that runtime. For version selection and recovery use [image updates](../features/images.md). To manage tags manually, edit the image tag in compose.yaml and run `kiln update SERVICE --apply` to pull the configured image and reconcile that service. Updates can recreate it. The CLI passes `--no-deps` to leave other services alone.

## Routing

Edit private aliases, credentials and fallback policy in the managed litellm.yaml and .env. Apply changes deliberately to the affected service. `kiln routes` reads the file and reports model IDs and explicit fallbacks for visible aliases. It is not a live routing trace. Neither the bar nor the CLI lists credentials. Check all providers and policy rules when privacy matters.

## Dedicated chat apps

The [launcher](../../Studio.qml) lists prerequisites separately. LiteLLM provides access to private Compose runtimes. Standalone endpoints can run independently. The [frontend controller](../../crates/kiln-core/src/studio/front.rs) checks the local Docker daemon and uses one randomly named project per app. Each project binds a loopback port and includes an internal socket forwarder. LibreChat also needs MongoDB. LobeHub uses PostgreSQL and Redis. Images are pinned by digest. No project receives the Docker socket or provider credentials.

For managed Basalt and llama.cpp the frontend records the original unit ID even when Kiln discovers a service started by an earlier build. This keeps the disconnect check valid across upgrades. The user service accepts a private bearer token on a Unix socket. It exposes model discovery for a single ID and authenticates chat completions for that ID. The [coding bridge](../../crates/kiln-core/src/clients.rs) retains its separate session lifetime and restricted routes. Frontend setup records the project as pending before startup. A failed launch rolls back the app, relay and session. If cleanup fails, the pending entry keeps Disconnect available for another attempt. Disconnect tolerates an already removed session file and preserves named volumes. See the [relay and deployment tests](../../tests/test_studio.py).

[Odysseus](../../README.md#run-ajax-with-llamacpp-and-odysseus) discovers the selected model by its actual ID to enable model-specific behavior. Other clients use `selected`. A Caddy sidecar shares the chat network namespace and accepts discovery on container loopback. It supplies the private socket token. Only the chat port is published on host loopback. ChromaDB has an independent volume. First open requires administrator setup. For an explicit router binding, the [relay](../../crates/kiln-core/src/studio/front.rs) checks the loopback adapter list and allows only the configured models at `/v1/systemone`. That router receives decision inputs. Without a port, the relay starts the [installed router](../features/abilities.md#tool-router) itself. The [relay tests](../../tests/test_studio.py) check token, model and route restrictions.

## Switching engines

[Switching](../../crates/kiln-core/src/studio/switch.rs) records the running engine, its file identity and its linked clients in the review. A failed launch restores that record. [Reconnecting](../../crates/kiln-core/src/studio/front.rs) keeps the relay token, Compose project, secret and volumes, and replaces the relay target. Compose recreates a client only when its settings changed, such as the AnythingLLM token limit. Odysseus clients may use names from earlier switches, all mapped to the current model. A failed reconnection marks the client as pending so Disconnect can clean it up. See the [decision](../decisions/DEC-20270102-18f69a-engine-switching.md) and [tests](../../tests/test_studio.py). The [local gateway](../features/gateway.md) can use the same path when you allow it.

## Gaming mode

[Gaming mode](../../crates/kiln-core/src/stack.rs) takes the same lock as managed engine changes. Kiln saves the pause marker before stopping the managed engine. If the marker cannot be saved, the engine keeps running. If the engine refuses to stop, Kiln removes the new marker. A dedicated client linked to that engine stays deployed and reconnects when gaming ends. The [managed stop path](../../crates/kiln-core/src/studio.rs) releases its GPU memory and expires the session. Even with no Compose services, the pause marker blocks new managed launches, builds and tuning trials. Gaming off restores only matching Compose container IDs. It then restarts the managed engine with fresh credentials if its model files still have the recorded identity. A failed restart leaves gaming mode off and the engine stopped. See [service tests](../../tests/test_binary.py) and [managed lifecycle tests](../../tests/test_studio.py). An engine that had already exited is cleared without a resume record, so gaming off never starts it.

## Sources

[Service panel](../../AddService.qml), [service deployment](../../crates/kiln-core/src/services.rs), [Stack operations](../../crates/kiln-core/src/stack.rs), [commands](../../crates/kiln/src/main.rs), [Compose template](../../crates/kiln-core/templates/compose.yaml), [router template](../../crates/kiln-core/templates/litellm.yaml), [adoption tests](../../tests/test_binary.py)

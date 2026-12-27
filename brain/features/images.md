# Updating service images

Open **Services** and choose **Check images** or press **i**. Hover over the arrow at the right of a service to see the newest available tag. Select the icon to open the version list. With the keyboard, select a row, use Left or Right to highlight the icon and press Enter. Up and Down select a version. Enter opens the update confirmation with Cancel selected.

**Skip version** hides the notification for that tag. The version remains selectable and a newer release can still show an arrow. Select the skipped version and choose **Stop skipping** to undo the preference. Kiln remembers one skipped version per service.

Checks are manual by default. **Daily checks** or **d** enables a check when the panel is open and the last check was at least 24 hours ago. Opening the panel after the interval triggers a check. A closed panel starts no checks. Kiln never installs an image on a schedule.

## Update all

After checking images, choose **Update all** or press **a** in **Services**. The count includes running services with a matching update. Skipping the newest version excludes that service until you stop skipping it or a newer version appears. To install an older version, use the individual service arrow.

Review the current and proposed tags, back up persistent data and confirm once. Kiln checks the full list before pulling anything. It updates services in the order shown and waits for each health check before proceeding. **Hide** closes the panel while the job continues.

If a step fails, later services stay untouched. Earlier updates remain installed. Inspect the failed service before retrying. Each service keeps its own **Roll back** action after replacement. If Docker loses contact during recreation, updating other services through Kiln preserves the interrupted service's recovery record. Check images again to review the remaining updates.

## Following an update

During an individual update or rollback, the panel shows the original tag and the confirmed destination, for example `v1.2.3 → v1.2.4`. The stage message changes as Kiln pulls the image, starts the container and checks its health. The moving bar indicates that the job is running. It cannot tell you the download speed or whether a transfer has stalled. **Hide** stops the animation and leaves the job running.

## Which versions appear?

Kiln uses anonymous tag lists from Docker Hub for Ollama and GHCR for Strata, LiteLLM and Open WebUI. It follows registry pagination and sorts numeric versions newest first. Candidates must be newer, have the same major version, use the same leading `v` convention and match the installed variant. For example, `0.2.27-cuda13` can offer `0.2.31-cuda13`. CUDA 12, ROCm, prerelease and floating tags stay out of that list.

The configured image must match the installed container and be a literal version of a bundled repository. Kiln leaves digests, interpolated image names, custom registries and shared definitions under operator control. Use the [Compose procedure](../architecture/deployment.md#fresh-project) for those projects. Check platform support and migration requirements in the publisher's release notes. Tag matching cannot guarantee that the release will run on your hardware or read existing data.

## Updating and recovering

Back up persistent data before updating. During a restart, other clients can see failed requests or use configured cloud fallbacks. Start a stopped service explicitly before updating it.

1. Select the version and choose **Update image**. Check the service and tag in the confirmation.
2. Kiln pulls that image before editing the Compose file. It checks the local daemon, service identity, image ID, routes, credentials and configuration again. A failed pull leaves the running service alone.
3. Kiln replaces only the selected image reference, creates the replacement without starting it and verifies its local image ID. It starts only that container by ID and reports Docker health. **Running** means Docker reports no health check. Test a real request before relying on the service.
4. If startup fails, inspect the service logs and select **Roll back** to restore the previous local image. The action also appears after a successful update and can recover a container missing after a failed recreation. Rollback asks for confirmation and restarts the service. It cannot reverse a database migration. Restore a compatible backup when required.

Keep the previous image locally until validation is complete. Kiln saves one rollback target per service in `~/.config/kiln/image-updates.json`, along with check results and preferences. Removing or retagging the image, editing configuration outside Kiln or replacing a container can invalidate the saved target. Review the current deployment before making manual repairs. A rollback that restores the Compose tag but fails to start the service leaves that tag in place for recovery.

## CLI

Run `kiln images check` to refresh and `kiln images status` to read cached results. Inspect `offers.SERVICE` for the image, versions and token. A per-service problem identifies an unsupported image or registry failure. Commands below use a selected tag and the token printed for that service. Review the deployment and back up your data before using `--apply`.

```bash
kiln images skip SERVICE TAG --token TOKEN
kiln images unskip SERVICE TAG
kiln images update SERVICE TAG --token TOKEN --apply
kiln images status
kiln images rollback SERVICE PREVIOUS_TAG --token ROLLBACK_TOKEN --apply
```

For rollback, read `rollbacks.SERVICE.previous` and use only the part after the last colon. For example, `ollama/ollama:0.40.21` gives `0.40.21`. Use the separate `rollbacks.SERVICE.token` from the same result. If Docker temporarily stopped answering during recreation, retry rollback after restoring access. Kiln checks the deployment and any replacement image before it proceeds.

Run `kiln images daily` to opt in to widget checks or `kiln images manual` to disable them. Neither command installs a background service.

For a batch, refresh with `kiln images check`, then save and review the plan in your shell.

```bash
plan=$(kiln images update-all)
printf '%s\n' "$plan"
```

An empty array means no services qualify. To apply the exact list you reviewed, run `kiln images update-all --data "$plan" --apply`. A changed list, container or deployment invalidates the plan.

## Sources

[Panel](../../ImageUpdates.qml), [activity bar](../../ProgressTrack.qml), [panel tests](../../tests/qml/drive.qml), [engine](../../Engine.qml), [registry](../../crates/kiln-core/src/services/registry.rs), [deployment](../../crates/kiln-core/src/services/images.rs), [command line](../../crates/kiln/src/main.rs)

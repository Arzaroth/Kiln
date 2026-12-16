# Distribution

## Release layout

Forgejo mirrors commits and tags to GitHub. For a version tag, CI runs the full test suite and builds separate Linux archives on x86_64 and aarch64. Publishing requires the tag, Cargo workspace version, manifest version and changelog heading to match. Each builder runs the CLI suite against its release binary and supplies the checksum of its own archive. The publisher verifies both archives against those checksums and includes one combined SHA256SUMS file.

Each `kiln-vX.Y.Z-linux-ARCH.tar.gz` wraps its files in a directory with the same base name. It contains the executable, manifest, installers, README, licence and the staged widget under `frontends/omarchy/arzaroth.kiln`. Cargo embeds generic templates and the private-network helpers. Private configuration, workloads and weights stay outside the archive.

## Installation

The checkout keeps the manifest and QML at the root for direct Omarchy Git installs. The script installer builds a checkout with Cargo or takes the packaged executable. It replaces `~/.local/bin/kiln` atomically and records the executable's SHA256 digest in `~/.local/share/kiln/.kiln-install`. When upgrading from Python it recognizes the old symlink only with a matching path and ownership marker. The old core remains inactive. The installers and self-update share an exclusive lock in the binary directory. If a development build has an empty ownership record, use `kiln --update` first. The installer will only adopt an identical executable in that case. Private files stay under `~/.config/kiln`.

The widget installer stages and validates the module, then asks the shell to rescan and enable it. If activation fails, the installer attempts to restore the previous binary and widget. Downloaded archives must match SHA256SUMS before extraction. Both files come from the same release.

The installer recognizes the previous ID `arzaroth.local-models` and the current ID `arzaroth.kiln`. The archive and staged manifest must agree. Every install checks the live bar layout for both IDs, even if the previous directory is gone. The installer reuses a matching entry, changes a lone alternate ID in place or enables the widget if neither ID is present. It refuses multiple Kiln entries. If activation fails after changing the bar, it tries to restore the previous entry along with the original plugin directory. Two existing plugin directories, a symlink, a Git checkout or a missing ownership marker block replacement. See the [migration steps](../../README.md#upgrading-from-arzarothlocal-models) for Git installations.

Omarchy can locate a string entry but requires an object to edit its ID. Migrating a bare ID requires the matching plugin directory so Kiln can restore the entry if insertion fails. Kiln disables the old entry, verifies the gap and asks Omarchy to put the new widget at the same section and index. Object entries keep their options during the ID change. The installer checks the directory identity after moving the previous widget and checks both plugin paths before finishing. If another installer takes either path and prevents safe restoration, Kiln prints the backup location and leaves the competing directory alone.

Kiln saves the section, index and settings before moving any plugin directory and checks them again after the shell rescan. Both installation and removal stop before moving a matching widget if Omarchy cannot restore its option keys. Rollback reverses only the expected ID change. It first verifies the original directory or, for a stale entry without an installation, checks that both paths are still absent. If a widget disappears during a rescan or bar operation, Kiln checks a digest of the remaining layout before asking Omarchy to put it back and restore its settings. Before a rollback rescan, Kiln checks for either the original entry or its exact migrated form. It leaves removals made during a build alone.

For a new entry, Kiln requests the slot after `omarchy.tray` or the end of the right section when the tray is absent. Even if both layout reads after enablement fail, rollback can remove the new entry only if it still occupies that slot without options and the surrounding layout and original paths match. Kiln checks for Git ownership before and after moving a failed widget. If rollback moves a competing plugin, Kiln tries to return it to its original path before restoring the backup. A conflict leaves the displaced files in the backup directory. Even on success, Kiln keeps the backup and prints its path if the saved directory has been replaced or has changed ownership. Failures restoring the CLI or moving a failed widget leave the backup available while other recovery steps continue.

The script uninstaller refuses mismatched bar and directory IDs. Run the widget installer to reconcile them. Uninstall moves the widget into a hidden backup and verifies the directory and ownership again before disabling it. It checks the resulting layout even if the disable command reports an error. If verification fails and the original directory is restored, rollback can put a missing widget back in its slot. When rollback cannot confirm the original settings, the backup contains the previous entry in `bar.json`. The script leaves the CLI installed. If the final rescan fails, retry `omarchy-shell shell rescanPlugins`.

The staging script hashes the manifest, module descriptor, QML, JavaScript and translations together. The installed root manifest points to `ui-<digest>/Widget.qml`. That directory contains the original manifest for the header. Each changed build gets new component URLs even when the version stays the same.

## Updates

The CLI supplies Selvedge with the release repository, platform names, binary and Omarchy payload. `kiln list --json` reads the cached status locally. Clicking the version or pressing **u** calls `kiln --check-update` to check GitHub for a matching platform archive. A successful check with no published build returns a null latest version. A failed request reports an error.

`kiln --update` uses Selvedge to replace the executable and refresh an installed widget. A CLI-only install stays CLI-only. After replacement Kiln refreshes the digest for an installer-managed command. Kiln checks the resulting widget version before asking Omarchy to rescan. If the binary updated but the widget failed, rerun the installer. Self-update refuses the old plugin directory, Git checkouts, symlinked widgets, unmarked plugin directories and externally owned packages. Use the original installation method in those cases.

## Sources

[Project and updater](../../crates/kiln/src/project.rs), [payload tests](../../crates/kiln/src/project/tests.rs), [installer](../../scripts/install.sh), [core installer](../../scripts/install-core.sh), [staging](../../scripts/stage-widget.sh), [packager](../../scripts/package.sh), [release workflow](../../.github/workflows/release.yml), [manifest](../../manifest.json)

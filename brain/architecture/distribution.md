# Distribution

Forgejo is the source of truth. Its SSH push mirror sends commits and tags to GitHub. GitHub Actions checks master and pull requests. A version tag runs the same checks, matches the manifest and extracts the corresponding changelog section before publishing the archive and SHA256SUMS.

The release ships the Python core and its generic templates. The core installer places them in `~/.local/share/kiln/core` and links the CLI under `~/.local/bin`. Private deployment files stay under `~/.config/kiln`. The plugin installer also runs the core installer.

Omarchy can clone the repository because the manifest sits at the root. Git installations use Omarchy's update command. The alternative installer stages the runtime and licence, validates the manifest and marks copies it owns. It refuses to overwrite a separate checkout. On upgrade failure it tries to restore the previous directory. The downloaded checksum detects corruption. The release and checksum share a trust boundary.

## Sources

[Installer](../../scripts/install.sh), [packager](../../scripts/package.sh), [release workflow](../../.github/workflows/release.yml), [manifest](../../manifest.json)

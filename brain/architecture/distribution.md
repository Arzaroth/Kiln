# Distribution

Forgejo is the source of truth. Its SSH push mirror sends commits and tags to GitHub. GitHub Actions checks master and pull requests. A version tag runs the same checks, matches the manifest and extracts the corresponding changelog section before publishing the archive and SHA256SUMS.

Omarchy can clone the repository because the manifest sits at the root. Git installations use Omarchy's update command. The alternative installer stages the runtime and licence, validates the manifest and marks copies it owns. It refuses to overwrite a separate checkout. On upgrade failure it tries to restore the previous directory. The downloaded checksum detects corruption. The release and checksum share a trust boundary.

## Sources

[Installer](../../scripts/install.sh), [packager](../../scripts/package.sh), [release workflow](../../.github/workflows/release.yml), [manifest](../../manifest.json)

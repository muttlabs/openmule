# Releasing

How maintainers publish a new version.

1. Bump the workspace `version` in `Cargo.toml`; everything takes it from there.
2. Commit, then tag and push: `git tag v0.2.0 && git push origin v0.2.0`.
3. `.github/workflows/release.yml` creates a **draft** release (a pre-release when the tag
   has a `-`, like `v0.2.0-rc.1`) and attaches everything to it:
   - desktop installers via `tauri-action`: Linux x86-64 (AppImage, deb, rpm), Windows
     x86-64 (MSI, NSIS) and arm64 (NSIS), macOS Apple silicon and Intel (dmg). Linux arm64
     too while the repository is public (GitHub's arm64 Linux runners are free only there);
   - the signed update bundles and `latest.json`, when `TAURI_SIGNING_PRIVATE_KEY` is set;
   - headless `openmuled` archives for Linux (x86-64, arm64, armv7; static musl), Windows
     (x86-64, arm64) and macOS (Apple silicon, Intel), each with the web UI in `ui/dist`;
   - the container image `ghcr.io/muttlabs/openmule` for amd64, arm64 and armv7, tagged
     `X.Y.Z`, `X.Y` and `latest` (pre-releases only `X.Y.Z-…`). It is assembled from the
     musl binaries above (`docker/release.Dockerfile`), so nothing compiles under QEMU.
     It is pushed to Docker Hub as well (`muttlabs/openmule`, or the `DOCKERHUB_IMAGE`
     variable) when `DOCKERHUB_USERNAME` (a variable or a secret) and the `DOCKERHUB_TOKEN` secret are set.
4. Check the draft, write the notes, publish it. Publishing is what makes it an update.

## Updates

- **Desktop app**: the status bar offers "Update to openmule X". It downloads the bundle
  for this system from that release (`latest.json`), checks its signature against the
  public key in `apps/desktop/tauri.conf.json`, installs it and restarts. The engine saves
  its part files first, so downloads carry on. Linux updates in place from the AppImage
  and the deb/rpm packages.
- **openmuled, Docker, the web UI**: they only tell you ("openmule X is out", linking to the
  release); update the binary or `docker pull` the new image.
- Final versions are found through the latest release's `latest.json`, so one published without
  that file is not announced.
- Pre-releases are only offered to those already running one, who also get the final version.
- Both read GitHub without a login, so they only see releases once the repository is public.

The update-signing key pair was made with `npx @tauri-apps/cli signer generate`. The
private key is not in the repository: it goes in the `TAURI_SIGNING_PRIVATE_KEY` secret
(and its password, if any, in `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`). Losing it means
installed apps can no longer be updated automatically, so keep a copy somewhere safe.
`apps/desktop/tauri.updater.conf.json` turns the update bundles on only in the release
workflow, so local builds don't need the key.

## Signing (repository secrets)

All of these are optional. openmule's own releases are not signed with Apple or Windows
certificates (macOS Gatekeeper and Windows SmartScreen ask users to confirm the first launch;
see [the guide](guide/desktop.md)), while forks that have certificates can add them here. The macOS
app is signed ad hoc, so Gatekeeper reports an unverified developer rather than a damaged app.

| Secret | What |
|---|---|
| `APPLE_CERTIFICATE` | Developer ID Application certificate, `.p12`, base64 |
| `APPLE_CERTIFICATE_PASSWORD` | Its password |
| `APPLE_SIGNING_IDENTITY` | e.g. `Developer ID Application: Name (TEAMID)` |
| `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID` | Notarization (app-specific password) |
| `WINDOWS_CERTIFICATE` | Code-signing certificate, `.pfx`, base64 |
| `WINDOWS_CERTIFICATE_PASSWORD` | Its password |
| `TAURI_SIGNING_PRIVATE_KEY` | Update-signing private key (see Updates) |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | Its password; empty if it has none |
| `DOCKERHUB_TOKEN` | Docker Hub access token (Read & Write), with `DOCKERHUB_USERNAME` (variable or secret) |

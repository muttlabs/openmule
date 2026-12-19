# Releasing

1. Bump `VERSION` in `crates/openmule-core/src/lib.rs`, the workspace `version` in
   `Cargo.toml` and `version` in `apps/desktop/tauri.conf.json` (if set) to the same number.
2. Commit, then tag and push: `git tag v0.2.0 && git push origin v0.2.0`.
3. `.github/workflows/release.yml` builds everything and attaches it to a **draft** release:
   - desktop installers (Linux AppImage/deb/rpm, Windows MSI/NSIS, macOS dmg for Apple
     silicon and Intel), via `tauri-action`;
   - headless `openmuled` archives for Linux (x86-64 and arm64, static musl), Windows and
     macOS, each with the web UI in `ui/dist`;
   - the container image `ghcr.io/<owner>/openmule:<tag>` and `:latest` for amd64 and arm64.
4. Check the draft, write the notes, publish it. Running clients see "openmule X is out"
   within a day (the daily check reads the latest non-draft, non-prerelease release).

## Signing (repository secrets)

Without these, the installers are built unsigned (macOS Gatekeeper and Windows SmartScreen
will warn).

| Secret | What |
|---|---|
| `APPLE_CERTIFICATE` | Developer ID Application certificate, `.p12`, base64 |
| `APPLE_CERTIFICATE_PASSWORD` | Its password |
| `APPLE_SIGNING_IDENTITY` | e.g. `Developer ID Application: Name (TEAMID)` |
| `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID` | Notarization (app-specific password) |
| `WINDOWS_CERTIFICATE` | Code-signing certificate, `.pfx`, base64 |
| `WINDOWS_CERTIFICATE_PASSWORD` | Its password |

## Updates

openmule only *tells* people about new versions (Settings → "Tell me when a new version is
out"); it never downloads or installs anything by itself. Self-installing updates (Tauri's
updater) need an update-signing key pair owned by the project; add them once releases
are public and the key's custody is decided.

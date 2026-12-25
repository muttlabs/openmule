# Desktop app

The desktop app contains everything: install it and you are done. Get it from the
[Releases](https://github.com/muttlabs/openmule/releases) page. Versions like `0.2.0-rc.1` are
test versions; pick the latest normal one unless you want to help test.

The installers are not signed with paid Apple or Microsoft certificates, which cost hundreds of
dollars a year, so your system asks you to confirm the first launch.

## Windows

Windows 10 and 11.

1. Download `openmule_<version>_x64-setup.exe`, or `_arm64-setup.exe` for Arm devices. There is
   an `.msi` for x64 too, for managed installs.
2. Run it. If SmartScreen says *Windows protected your PC*, click **More info**, then
   **Run anyway**.
3. Allow openmule through Windows Firewall when asked, on private and public networks, so that
   other users can reach you.

The installer adds the Microsoft Edge WebView2 runtime if it is missing.

## macOS

1. Download `openmule_<version>_aarch64.dmg` for Apple silicon (M1 and later) or `_x64.dmg` for
   Intel.
2. Open it and drag **openmule** to **Applications**.
3. Open openmule. macOS says it cannot verify the developer: click **Done**, go to
   **System Settings → Privacy & Security**, scroll down and click **Open Anyway**.

You do this only once. If macOS says the app *is damaged and can't be opened*, run this in
Terminal and open it again:

```sh
xattr -dr com.apple.quarantine /Applications/openmule.app
```

## Linux

| Format | For | Install |
|---|---|---|
| `.AppImage` | any distribution | `chmod +x openmule_*.AppImage`, then run it |
| `.deb` | Debian, Ubuntu, Mint… | `sudo apt install ./openmule_*.deb` |
| `.rpm` | Fedora, openSUSE… | `sudo dnf install ./openmule-*.rpm` |

The app needs WebKitGTK 4.1; the `.deb` and `.rpm` packages install it.

## Closing and quitting

Closing the window leaves openmule running in the tray (the menu bar on macOS), so downloads go
on. Choose **Quit** in the tray menu to stop it.

After the first start, `ed2k://` links you click in the browser open in openmule.

Under **Settings → General** you can have openmule open by itself when you sign in, in the tray, and
keep the computer awake while files are moving.

Next: [First steps](first-steps.md).

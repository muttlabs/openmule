# Updates and your data

## Updating

openmule looks for a new version once a day and tells you in the bar at the bottom. Nothing is
installed without you.

- **Desktop app**: click the notice. openmule downloads the new version, checks its signature,
  installs it and restarts. Your downloads carry on.
- **Daemon**: replace the files with those of the new archive and restart it.
- **Docker**: pull the new image and create the container again. See [Docker](docker.md).

**Settings → General** shows the version you have. Test versions (`-rc`) are only offered
if you already use one. To stop the check, turn off *Tell me when a new version is out*.

## Where your data is

| System | Folder |
|---|---|
| Windows | `%APPDATA%\openmule` |
| macOS | `~/Library/Application Support/openmule` |
| Linux | `~/.config/openmule`, or `$XDG_CONFIG_HOME/openmule` |
| Docker | `/config` |

It holds your settings (`openmule.toml`), identity, credits, server list and list of shared
files. The `Temp` and `Incoming` folders, with your downloads, are there too unless you moved
them.

## Backups

**Settings → General → Save a backup** gives you a ZIP file with your identity, credits, servers, list
of shared files, statistics and settings. **Restore a backup**, on this computer or a new one, puts it in
place the next time openmule starts; what it replaces is kept in a `replaced-…` folder with your data.

It doesn't hold the downloads: to keep those too, quit openmule and copy the whole data folder.

Keep backups private: whoever has your identity can use your credits, and the settings hold your access
tokens. Don't run the same identity on two computers at once.

## Uninstalling

Uninstalling leaves the data folder in place. Delete it by hand to remove everything, after
taking out the downloads you want to keep.

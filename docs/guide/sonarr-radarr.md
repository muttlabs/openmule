# Sonarr and Radarr

[Sonarr](https://sonarr.tv) and [Radarr](https://radarr.video) can search eD2K and Kad through
openmule and import what it downloads. To them, openmule looks like a Torznab indexer and an
aria2 download client.

## Set it up

First create a token under **Settings → Remote access**, with the rights *Use (download, search…)*. Then, in each program:

1. **Settings → Download Clients → + → Aria2**

   | Field | Value |
   |---|---|
   | Host, Port | where openmule is, `4680` |
   | XML RPC Path | `/rpc/sonarr` in Sonarr, `/rpc/radarr` in Radarr |
   | Secret Token | the token |

2. **Settings → Indexers → + → Torznab**

   | Field | Value |
   |---|---|
   | URL | `http://<openmule>:4680/torznab` |
   | API Path | `/api` |
   | API Key | the token |
   | Download Client (advanced settings) | the one from step 1 |

**Don't leave *Download Client* empty** if you also use a torrent client. To Sonarr and Radarr,
openmule's results are torrents: they may send them to that client, where they never start. Choose
the torrent client in your other indexers too, because openmule refuses torrents.

## Folders

The programs look for finished files at the path that openmule gives them. With Docker, mount
openmule's finished downloads folder at the same path in all the containers, or add a *Remote Path
Mapping*.

If that folder and the library are on the same disk, and the program sees both inside one mounted
folder, the import takes no extra space (it is a hard link). Otherwise it is a second copy.

## What to expect

- eD2K queues are slow. It works best next to other sources, and for old or rare titles.
- A search takes up to 40 seconds for each title that the series or film has.
- Names such as `Temporada 1 Capitulo 2` become `Title S01E02 …` when they clearly are the episode
  asked for. Films without a year in their name are listed, but the programs don't take them.
- Downloads go to a category named after the program, which can have its own folder. They stay
  shared after the import.
- A download that receives nothing for three days is given up, and the program looks for another.
  openmule cancels it if it had nothing, and pauses it otherwise.
- eD2K has no list of new files. The results of your
  [saved searches](searching.md) take its place.

## If something doesn't work

- **openmule is not in the interactive search.** The download client alone is not enough: add the
  indexer too (step 2), with *Enable Interactive Search* on.
- **The indexer is there, but finds nothing.** Check that openmule is connected, and search for the
  same title in openmule. The programs use the title they know, often the English one. Files whose
  name doesn't clearly say which episode it is are left out, and so are likely fakes.
- **The download is not in openmule.** Look under **All**: **Active** only shows what is receiving data
  right now. If it is not there, it probably went to your torrent client: set *Download Client* in the
  indexer, remove the download from the other client and ask for it again.
- **A download started in openmule is not in *Activity*.** The programs only see what they asked for.
  When it finishes, use their *Manual Import*.
- **It finishes but is not imported.** The program can't see the file at that path: see [Folders](#folders).

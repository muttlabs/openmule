# Troubleshooting

The **Network** page says what is wrong and how to fix it, and shows the log.

## I have a Low ID

See [Getting a High ID](high-id.md). If you have just opened the ports, disconnect from the server
and connect again.

## Downloads don't start

- *In queue* is normal: each source serves a few people at a time.
- With no sources, the file may be too rare. Leave it there: they may appear in days.
- Check that you are connected to a server and to Kad.

## It is slow

- Get a High ID and share more.
- Don't limit the upload too much: your credits depend on it.
- Several downloads at once use your connection better than one.

## It doesn't connect to any server

Servers come and go. Try another one in **Network**, or download the list again by adding its
URL. Kad works without servers.

## The web UI doesn't open

- By default the daemon only answers on its own machine. See [Remote access](remote-access.md).
- Check that nothing else uses port 4680.

## I lost the access token

It is `api_token` in `openmule.toml`, in the [data folder](updates.md). You can change it there and
restart.

## Docker can't write files

The user of the container must own the mounted folders. See [Docker](docker.md).

## A video doesn't play in the browser

Install `ffmpeg` on the machine that runs openmule. See [Playing and previewing](playing.md).

## It says that another instance is running

Two openmules on the same computer can't use the same ports or data folder. If the desktop app finds one
running on the computer, it connects to it.

## Reporting a problem

Look at the [open issues](https://github.com/muttlabs/openmule/issues), and open one if yours is
not there. Say your system, the version (**Settings → General**) and what the log says.
Remove from the log anything you don't want to publish, such as IP addresses. Security problems go
through the [security policy](../../SECURITY.md) instead.

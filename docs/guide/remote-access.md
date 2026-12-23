# Remote access

The daemon and the Docker image serve a web UI on port 4680 that works on computers, tablets and
phones. With Docker it is ready to use. The daemon only answers on its own machine until you say
otherwise.

## Open it to other devices

1. Set the address to `0.0.0.0:4680`: under **Settings → Remote access**, with
   `api_bind = "0.0.0.0:4680"` in `openmule.toml`, or with `OPENMULE_API_BIND`.
2. Restart openmule. It makes an access token and writes it to the log and to `openmule.toml`
   (`api_token`). You can also set your own.
3. Open `http://<host>:4680` in the other device and enter the token.

## From the desktop app

The desktop app can control another openmule: **Settings → Connections → Another openmule…**. Remember it with a name, for example *NAS*, to go back and forth.

## Access tokens

The main token can do everything. Under **Settings → Remote access → Access tokens** you
can create others for each person, app or dashboard, and revoke them one by one:

| Rights | Can |
|---|---|
| Look only | see lists and state, but not open files |
| Use (download, search…) | also search, download, pause, connect and play files |
| Everything | also change settings and tokens, and rename, move or delete files |

A token is shown only once, when you create it.

## Outside your home

The web UI uses plain HTTP, so don't open port 4680 to the internet. Use a VPN to your home
network (WireGuard, Tailscale…), or a reverse proxy with HTTPS. With [Caddy](https://caddyserver.com)
it takes three lines:

```
openmule.example.com {
    reverse_proxy 127.0.0.1:4680
}
```

Always set an access token when you use a proxy. Requests from the proxy come from the same
machine.

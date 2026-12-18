# openmule

A modern, cross-platform client for the **eD2K** and **Kademlia (Kad)**
networks, written in Rust. openmule aims to speak everything eMule and aMule
speak — servers, Kad, source exchange, AICH, obfuscation, LowID callbacks — with
a clean, modern UI for Windows, Linux and macOS, a headless daemon and a
web/mobile remote.

> **Status: early development (milestone M0).** The foundations (hashing,
> packet codec, data-file parsers) exist; the client does not connect to the
> network yet. See the [roadmap](docs/roadmap.md).

## What's here

| Crate | Purpose |
|---|---|
| `openmule-proto` | MD4/ed2k and AICH hashing, tags, packet framing (incl. zlib), opcodes, `ed2k://` links |
| `openmule-kad` | Kad IDs and XOR distance, `nodes.dat` |
| `openmule-storage` | `server.met`, `known.met`, `*.part.met`, `clients.met` (credits + score ratio), IP filter |
| `openmule-tool` | Developer CLI: `hash` files into ed2k links, `dump` eMule/aMule data files, parse `link`s |

```sh
cargo test --workspace
cargo run -p openmule-tool -- hash some.file
cargo run -p openmule-tool -- dump ~/.aMule/server.met
```

## Documentation

Start at [`docs/`](docs/README.md): architecture, decision records (ADRs),
protocol notes, the eMule/aMule feature inventory, the roadmap and the list of
proposed modern features.

## Credits

openmule stands on the shoulders of the projects that built and still maintain
the eD2K/Kad ecosystem. Its protocol logic is derived from:

- **eMule** — Merkur, the eMule team and the eMule Community developers
  (<https://github.com/irwir/eMule>).
- **aMule** — the aMule team and contributors, now maintained at
  <https://github.com/amule-org/amule>.

openmule is an independent project, not affiliated with or endorsed by either.

## License

GPL-3.0-or-later (see [LICENSE](LICENSE) and
[ADR 0001](docs/adr/0001-license.md)). eMule and aMule are licensed
GPL-2.0-or-later.

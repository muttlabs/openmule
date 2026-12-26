# Data file formats

All little-endian. Parsers/writers live in `openmule-storage` and
`openmule-kad`; each has round-trip and malformed-input tests.

| File | Purpose | openmule |
|---|---|---|
| `server.met` | server list | `openmule_storage::server_met` |
| `known.met` | hashed files + stats | `openmule_storage::known_met` |
| `known2_64.met` | AICH hash sets of known files | planned |
| `NNN.part.met` (+ `.bak`) | download metadata | `openmule_storage::part_met` |
| `clients.met` | credits | `openmule_storage::credits` |
| `nodes.dat` | Kad contacts | `openmule_kad::nodes_dat` |
| `ipfilter.dat` / `.p2p` | IP filter | `openmule_storage::ipfilter` |
| `key_index.dat`, `src_index.dat`, `load_index.dat` | Kad index | planned (optional) |
| `cancelled.met`, `shareddir.dat`, `addresses.dat`, `staticservers.dat` | misc | planned |
| `cryptkey.dat` | SUI RSA key (PKCS#8 DER, base64) | planned |
| `preferences.ini`, `preferences.dat`, `amule.conf` | settings | import only |

## server.met
`u8 0xE0` · `u32 n` · n × (`ip[4]` · `port u16` · `u32 tagcount` · tags).
Tags: name 0x01, description 0x0B, ping 0x0C, fail 0x0D, preference 0x0E,
dynip 0x85, max users 0x87, soft/hard files 0x88/0x89, last ping 0x90,
version 0x91, UDP flags 0x92, aux ports 0x93, LowID users 0x94, UDP key
0x95/0x96, obfuscation ports 0x97/0x98.

## known.met
`u8 0x0E|0x0F` · `u32 n` · n × (`mtime u32` · hashset · `u32 tagcount` · tags).
Hashset = `md4[16]` · `u16 count` · count × `md4[16]`.
Tags: name, size (+`FILESIZE_HI`), priority, all-time stats
(`FT_ATTRANSFERRED(HI)`, `ATREQUESTED`, `ATACCEPTED`), Kad publish times,
AICH master hash, media metadata, rating/comment.

## part.met
`u8 0xE0|0xE2` · `mtime u32` · hashset · `u32 tagcount` · tags. Gaps are
string-named tags `"\x09<k>"` (start) and `"\x0A<k>"` (end, exclusive).
Other tags: name, size, transferred, status (paused/stopped), priority,
category, last-seen-complete, corrupted parts, AICH hash set.

## clients.met
`u8 0x12` · `u32 n` · n × 119-byte records: user hash, uploaded/downloaded
(lo+hi 32-bit halves), last seen, 2 reserved bytes, key size, 80-byte
public key. Version `0x11` lacks the last 81 bytes. Entries unseen for
150 days are expired.

## emfriends.met
`u8 0x0E` · `u32 n` · n × (user hash, `u32` ip, `u16` port, `u32` last seen,
`u32` last chatted, `u32` tag count, tags). Tag `0x01` is the name. Tag `0x02`
is the friend slot in aMule (integer) and the Kad ID in eMule (hash).

## nodes.dat
See `crates/openmule-kad/src/nodes_dat.rs` header: v0 (count first), v1/v2
(`0, version, count`), v3 (`0, 3, edition, count`, edition 1 = bootstrap
list). Contact: id (4×u32 LE, MSW first), ip as host-order `u32`, UDP, TCP,
Kad version, [UDP key, key IP, verified].

## ipfilter
eMule text format `start - end , level , description` (zero-padded octets
allowed) and PeerGuardian `description:start-end`. Range blocks when
`level < filter level` (default 127).

# eD2K protocol notes

Notes for implementers, distilled from eMule 0.72a-community (`srchybrid/`) and
aMule 3.2 (`src/`). File references point into those trees (see
[`../upstream.md`](../upstream.md)). Constants are mirrored in
`crates/openmule-proto/src/opcodes.rs`.

All integers are **little-endian**. IPv4 addresses in packets are 4 bytes in
network order (i.e. `a.b.c.d` as bytes `a b c d`), read by eMule as a `uint32`.

## 1. Framing

| Transport | Layout |
|---|---|
| TCP | `proto u8` · `size u32` (= 1 + payload) · `opcode u8` · payload |
| UDP | `proto u8` · `opcode u8` · payload |

`proto` values:

| Byte | Meaning |
|---|---|
| `0xE3` | eDonkey (classic opcodes, client↔server and client↔client) |
| `0xC5` | eMule extensions |
| `0xD4` | zlib-compressed eMule packet (inflates to `0xC5`) |
| `0xE4` | Kademlia 2 (UDP) |
| `0xE5` | zlib-compressed Kad packet (inflates to `0xE4`) |
| `0xA3`, `0xB2` | reserved, never used as first byte of plain UDP (obfuscation relies on it) |

eMule rejects TCP packets larger than 2,000,000 bytes (`EMSocket.cpp`).
openmule enforces the same bound, including after zlib inflation.

## 2. Tags

Typed key/value records used in almost every packet and met file
(`Packets.cpp: CTag`). Implemented in `openmule_proto::tag`.

| Type | Value |
|---|---|
| `0x01` HASH | 16 bytes |
| `0x02` STRING | `u16 len` + bytes (UTF-8; legacy ANSI) |
| `0x03` UINT32 · `0x08` UINT16 · `0x09` UINT8 · `0x0B` UINT64 | integer |
| `0x04` FLOAT32 | 4 bytes |
| `0x05` BOOL · `0x06` BOOLARRAY | legacy, read and ignored |
| `0x07` BLOB | `u32 len` + bytes |
| `0x0A` BSOB | `u8 len` + bytes |
| `0x11..0x20` STR1..STR16 | string of 1..16 bytes, no length field |

Name: `u16 len` + bytes; a 1-byte name is an ID (`FT_*`, `ST_*`, `CT_*`).
In the "new ed2k tag" wire form, type bit `0x80` means "1-byte ID follows,
no length". Met files always use the long form, store integers as
UINT32/UINT64 and prefix non-ASCII strings with a UTF-8 BOM.

## 3. Identity

- **User hash**: 16 random bytes, persistent (`preferences.dat`); byte 5 = 14
  and byte 14 = 111 mark eMule clients.
- **Client ID**: assigned by the server at login. `ID >= 0x01000000` is a
  **HighID** and equals the public IPv4 (as `u32`); smaller values are
  **LowID**s (firewalled, reachable only through the server/buddy callback).
- **Secure User Identification** (SUI): RSA-384 key pair (`cryptkey.dat`);
  peers sign a challenge (`OP_PUBLICKEY`, `OP_SIGNATURE`, `OP_SECIDENTSTATE`)
  so credits cannot be stolen by hash spoofing.

## 4. Client ↔ server (TCP, default port 4661 and others)

1. Connect (optionally obfuscated, see [obfuscation.md](obfuscation.md)).
2. `OP_LOGINREQUEST`: user hash, client ID (0), TCP port, tags
   (`CT_NAME`, `CT_VERSION`=0x3C, `CT_SERVER_FLAGS` = `SRVCAP_*` bitmask,
   `CT_EMULE_VERSION`).
   `SRVCAP_*`: ZLIB 0x1, IP_IN_LOGIN 0x2, AUXPORT 0x4, NEWTAGS 0x8,
   UNICODE 0x10, LARGEFILES 0x100, SUPPORTCRYPT 0x200, REQUESTCRYPT 0x400,
   REQUIRECRYPT 0x800.
3. Server answers `OP_SERVERMESSAGE` (MOTD), `OP_IDCHANGE` (our ID + TCP
   flags: compression, new tags, unicode, related search, large files,
   obfuscation), `OP_SERVERSTATUS` (users, files), `OP_SERVERIDENT`.
4. Client publishes its shared files with `OP_OFFERFILES` (hash, client
   ID/port or special values for complete/incomplete, tags). Servers cap the
   number of files (soft/hard limits announced by the server).
5. Searching: `OP_SEARCHREQUEST` carries a boolean expression tree in prefix
   notation (AND/OR/NOT operators, string terms, typed meta tags such as size
   min/max, type, extension, availability). Results come in
   `OP_SEARCHRESULT`; `OP_QUERY_MORE_RESULT` pages.
6. Sources: `OP_GETSOURCES` (or `_OBFU`) per file; answer
   `OP_FOUNDSOURCES(_OBFU)` lists `ID u32, port u16` (+crypt options and user
   hash in the obfuscated variant). Re-ask at most every 15 min per server
   (`SERVERREASKTIME`).
7. LowID callbacks: a HighID client asks the server with
   `OP_CALLBACKREQUEST(lowid)`; the server tells the LowID client
   (`OP_CALLBACKREQUESTED ip,port`) to connect out.

## 5. Client ↔ server (UDP, server TCP port + 4)

Global search and source queries to servers we are not connected to:
`OP_GLOBSEARCHREQ/2/3`, `OP_GLOBGETSOURCES/2` (several hashes per packet),
`OP_GLOBSERVSTATREQ/RES` (ping with challenge; returns users, files, limits,
UDP flags, obfuscation ports and the server's UDP key), `OP_SERVER_DESC_REQ/RES`.
UDP to servers can be obfuscated with a key derived from the server's
`ST_UDPKEY`.

## 6. Client ↔ client (TCP, default 4662)

Handshake: `OP_HELLO` (hash-size byte 16, user hash, client ID, port, tags,
server IP/port) answered by `OP_HELLOANSWER`. Important hello tags:
`CT_NAME`, `CT_VERSION`, `CT_EMULE_UDPPORTS`, `CT_EMULE_VERSION`,
`CT_EMULE_MISCOPTIONS1/2` (bitfields announcing AICH, unicode, UDP version,
compression, secure ident, source exchange, extended requests, comments,
preview, multipacket, large files, Ext2 file identifiers, direct UDP callback,
chat captchas, crypt support/request/require), `CT_EMULE_BUDDYIP/UDP`
(LowID's buddy), `CT_MOD_VERSION`.
eMule-only info used to come in `OP_EMULEINFO`; modern clients rely on hello
tags.

Download conversation (simplified, `DownloadClient.cpp`):

```
A: OP_MULTIPACKET_EXT2 (file identifier: md4 [+size] [+aich]; requests:
   OP_REQUESTFILENAME, OP_SETREQFILEID, OP_REQUESTSOURCES2, OP_AICHFILEHASHREQ)
B: OP_MULTIPACKETANSWER_EXT2 (OP_REQFILENAMEANSWER, OP_FILESTATUS part bitmap, ...)
A: OP_HASHSETREQUEST2   (if we lack the part hash set)    B: OP_HASHSETANSWER2
A: OP_STARTUPLOADREQ                                       B: OP_QUEUERANKING | OP_ACCEPTUPLOADREQ
A: OP_REQUESTPARTS(_I64) 3 block ranges                    B: OP_SENDINGPART(_I64) / OP_COMPRESSEDPART(_I64)
```

- Files are transferred in blocks of up to `EMBLOCKSIZE` (180 KiB) inside
  parts of `PARTSIZE` (9,728,000 bytes). Parts are verified against MD4
  part hashes; on failure, AICH recovery (`OP_AICHREQUEST/ANSWER`) pinpoints
  corrupt 180 KiB blocks so only those are re-downloaded.
- Waiting sources re-ask with UDP `OP_REASKFILEPING` every ~29 minutes
  (`FILEREASKTIME`) and get `OP_REASKACK` (queue rank), `OP_QUEUEFULL` or
  `OP_FILENOTFOUND`.
- **Source exchange (SX2)**: `OP_REQUESTSOURCES2` / `OP_ANSWERSOURCES2`
  (version 4) — peers share the sources they know for a file.
- Other features: shared file / directory browsing (`OP_ASKSHAREDFILES…`),
  chat (`OP_MESSAGE`, captcha), comments and ratings (`OP_FILEDESC`),
  preview (`OP_REQUESTPREVIEW`), public IP discovery (`OP_PUBLICIP_REQ`),
  buddy keep-alive (`OP_BUDDYPING/PONG`), direct callback (`OP_CALLBACK`,
  `OP_DIRECTCALLBACKREQ`).

## 7. Upload queue and credits

Score of a waiting client (`UploadClient.cpp: GetScore`):

```
score = waiting_seconds × credit_ratio × file_priority / 10   (× 0.5 for very old clients)
file_priority: very low 2, low 6, normal 7, high 9, very high (release) 18
```

Credit ratio (`ClientCredits.cpp: GetScoreRatio`, implemented in
`openmule_storage::credits`): 1 when we downloaded < 1 MiB from them, else
`min(2·down/up, sqrt(down_MiB + 2), ramp)` clamped to `[1, 10]`; failed secure
identification forces 1. Upload slots are opened when bandwidth allows; a slot
ends after a session limit (`SESSIONMAXTRANS` ≈ one part, or 1 hour).

## 8. File identity and hashing

Implemented in `openmule_proto::{hash, aich}`.

- **MD4 ("ed2k hash")**: see `hash.rs` docs; files that are an exact multiple
  of `PARTSIZE` get an extra hash of the empty string (eMule quirk).
  Reference value: 9,728,000 zero bytes → `fc21d9af828f92a8df64beac3357425d`.
- **AICH**: SHA-1 Merkle tree over 180 KiB blocks, blocks restart at each part;
  tree shape per `SHAHashSet.cpp`. Master hash is shown base32 in links
  (`h=`). Trusted when enough independent sources agree (or from a link).

## 9. Large files

Files > 4 GiB (`OLD_MAX_FILE_SIZE`) need the `_I64` opcodes, 64-bit size tags
and the `LARGEFILES` capability; part.met version `0xE2`. Maximum 256 GiB.

## 10. Legacy bits we will not implement

PeerCache (`OP_PEERCACHE_*`), Kad1 opcodes, MLDonkey quirks, edonkey "old
style" part files, IRC, the original Webinterface/MobileMule protocols, the
`OP_MULTIPACKET` (non-Ext2) variant when talking to modern peers — see
[../features.md](../features.md).

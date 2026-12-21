# Upstream projects

openmule is a new Rust code base, but its protocol logic (packet handling,
formulas, file formats) is derived from these GPL projects, which is why
openmule is GPL too (see ADR 0001). We gratefully credit their authors; see
`README.md` → "Credits".

| Project | Repository | Reference revision used for docs |
|---|---|---|
| eMule (community builds 0.50b → 0.72a) | <https://github.com/irwir/eMule> | tag `eMule_v0.72a-community` |
| aMule (3.x, maintained) | <https://github.com/amule-org/amule> | `master` @ 2026-12-18 (3.2.0+) |
| aMule (old org, unmaintained) | <https://github.com/amule-project/amule> | for history only |

Protocol extensions openmule speaks for compatibility, with the projects that designed
them (credited in `README.md` too). aMule's `docs/IPv6.md`, `docs/IPv6_Server_Sources.md`
and `docs/NAT_T_Protocol.md` describe them on the wire.

| Extension | Project | Repository |
|---|---|---|
| NAT-T over QUIC (`0xB2` frames, `EAQC`, `EAQN1`), Kad IPv6 tag | eMuleAI | <https://github.com/eMuleAI/eMuleAI> |
| IPv6 peers, IPv6 IP filter lines | emule-qt | <https://github.com/ModderMule/emule-qt> |
| IPv6 server callback, LowID hole punch (`0x60`–`0x62`, `0x9F`), wake keepalive (0.9.85), cross-server NAT callback (0.9.86) | ed2k-server | <https://github.com/andrey23127/ed2k-server> |
| NAT callback (`0xA6`, `0x37`, `0xA7`) | eserver (Lugdunum) 17.15 | closed source; the eMule wiki's "NatT protocol" page |

Upstream sources are **never** committed to this repository. Fetch them into a
sibling scratch directory:

```sh
scripts/fetch-upstream.sh            # -> ../_upstream/{emule,amule}
scripts/fetch-upstream.sh /some/dir  # custom location
```

Useful upstream entry points:

| Topic | eMule (`srchybrid/`) | aMule (`src/`) |
|---|---|---|
| Opcodes & constants | `Opcodes.h` | `include/protocol/**`, `include/common/` |
| Tags | `Packets.cpp` | `Tag.cpp` |
| Client protocol | `BaseClient.cpp`, `DownloadClient.cpp`, `UploadClient.cpp`, `ListenSocket.cpp` | same names |
| Server protocol | `ServerSocket.cpp`, `ServerConnect.cpp`, `UDPSocket.cpp` | `ServerSocket.cpp`, `ServerUDPSocket.cpp` |
| Hashing | `KnownFile.cpp`, `FileIdentifier.cpp`, `SHAHashSet.cpp` | `SHAHashSet.cpp`, `KnownFile.cpp` |
| Obfuscation | `EncryptedStreamSocket.cpp`, `EncryptedDatagramSocket.cpp` | same |
| Kad | `kademlia/**` | `kademlia/**` |
| Credits | `ClientCredits.cpp` | `ClientCredits*.cpp` |
| Remote control | `WebServer.cpp` | `ExternalConn.cpp`, `docs/EC_Protocol.md`, amuleapi |
| Tests / vectors | – | `unittests/tests/**` (RC4, tags, UInt128, obfuscation, packets) |

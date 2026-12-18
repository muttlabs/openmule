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

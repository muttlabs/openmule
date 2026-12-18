# Kademlia (Kad2) notes

eMule's Kad lives in `srchybrid/kademlia/`, aMule's in `src/kademlia/`. Kad
packets are UDP with protocol byte `0xE4` (`0xE5` packed). Current protocol
version is `0x0a` (eMule 0.50a+). openmule only implements Kad2; Kad1
opcodes (`*_DEPRECATED`) are ignored.

## IDs and distance

- 128-bit IDs (`CUInt128`), XOR metric. On the wire and in `nodes.dat` an ID
  is four little-endian `u32` words, most significant word first
  (`openmule_kad::KadId::read`).
- File IDs = MD4 file hash read big-endian. Keyword IDs = MD4 of the
  lower-cased UTF-8 keyword (eMule splits search strings into words and uses
  the longest/first valid one as the lookup key).
- Store/search tolerance: a node accepts a publish/search for a target when the
  top 32 bits of `distance(node, target)` are below `SEARCHTOLERANCE`
  (`0x01000000`), i.e. the first 8 bits match.

## Routing table

Binary tree of zones (`routing/RoutingZone.cpp`). Leaves are bins of up to
`K = 10` contacts. A bin splits when full if its level < `KBASE` (4) or it
lies in the region close to our own ID (zone index < `KK` = 5). Contacts carry
type 0..4 (aging: promoted when they answer, dropped after missed hellos),
Kad version, UDP key and a "verified" flag (answered `HELLO_RES_ACK`). The
table is saved to `nodes.dat` (see [file-formats.md](file-formats.md)).

Bootstrapping uses `KADEMLIA2_BOOTSTRAP_REQ/RES` against any known contact
(from `nodes.dat`, a `nodeslist` link or a server-provided IP), then
`KADEMLIA2_HELLO_REQ/RES/RES_ACK` to verify contacts.

## Lookups

Iterative, `ALPHA_QUERY = 3` parallel requests (aMule 3.x widens the frontier
adaptively). `KADEMLIA2_REQ` = `type` (`FIND_NODE` 0x0B, `FIND_VALUE` 0x02,
`STORE` 0x04 — how many contacts to return), `target`, `receiver id`;
answer `KADEMLIA2_RES` = list of closer contacts. Once close enough the
actual request is sent:

| Purpose | Request | Answer |
|---|---|---|
| Keyword search | `SEARCH_KEY_REQ` (+ optional search expression) | `SEARCH_RES` (file hash + tags: name, size, type, sources, AICH…) |
| Source search | `SEARCH_SOURCE_REQ` (file id, start, size) | `SEARCH_RES` (client hash + IP/ports/type/buddy/crypt tags) |
| Notes (comments) | `SEARCH_NOTES_REQ` | `SEARCH_RES` |
| Publish keyword | `PUBLISH_KEY_REQ` (keyword → files) | `PUBLISH_RES` (load) |
| Publish source | `PUBLISH_SOURCE_REQ` | `PUBLISH_RES` |
| Publish notes | `PUBLISH_NOTES_REQ` | `PUBLISH_RES` |

Publishing cadence (`Opcodes.h`): sources every 5 h, keywords and notes every
24 h, to the 10 closest nodes. Index limits: 50k keywords, 60k entries,
1000 sources/file, 150 notes/file. A node's "load" in `PUBLISH_RES` lets
publishers back off.

## Firewall and LowID support

- `KADEMLIA_FIREWALLED2_REQ` asks peers to connect back on TCP; the result
  decides if we are firewalled. `KADEMLIA2_FIREWALLUDP` + `OP_FWCHECKUDPREQ`
  test UDP reachability (`UDPFirewallTester.cpp`).
- Firewalled nodes find a **buddy** (a non-firewalled node close to
  `~our_id`) with `KADEMLIA_FINDBUDDY_REQ/RES`, keep a TCP connection to it
  and publish sources with buddy IP/port. Others reach them via
  `KADEMLIA_CALLBACK_REQ` to the buddy, relayed as `OP_CALLBACK`.
- `KADEMLIA2_PING/PONG` keep NAT mappings alive and report our external UDP
  port.

## Obfuscation

Kad packets are obfuscated with RC4 keyed by the receiver's Kad ID or its
UDP verify key; see [obfuscation.md](obfuscation.md).

## Abuse resistance

`net/PacketTracking.cpp` rate-limits requests per IP and opcode and only
accepts answers to requests we sent. aMule 3.2 fixed several remote-crash and
inflation issues (see its CHANGELOG "Security" section); openmule treats
every length/count field as hostile and validates before allocating.

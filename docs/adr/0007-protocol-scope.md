# ADR 0007 – Protocol scope

## Decision
Implement, interoperably with eMule ≥ 0.50 and aMule ≥ 2.3:
eD2K client↔server (TCP+UDP), client↔client incl. eMule extensions (Ext2
multipacket, SX2, AICH, large files, compression, secure ident, captcha
chat), Kad2 (version 0x0a) incl. firewall checks, buddies and callbacks,
protocol obfuscation, UPnP/PCP.

Do **not** implement: Kad1, PeerCache, IRC, edonkey "old-style" part files,
legacy web server templates, MobileMule, aMule EC protocol (for now).

Track and later adopt (once stable and agreed with aMule): IPv6 sources/Kad,
server-coordinated NAT traversal + uTP hole punching, QUIC.

Be a good citizen: honest client identification (own `CT_EMULE_VERSION`
compatible client ID and mod string "openmule"), no ratio cheats, sane
default limits (connections, re-ask times exactly as upstream).

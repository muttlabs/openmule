# Reachability: LowID, callbacks, buddies, NAT traversal

| Mechanism | Specified by | openmule |
|---|---|---|
| UPnP IGD port mapping, IGD2 IPv6 pinholes | UPnP Forum | done (`nat.rs`) |
| NAT-PMP / PCP | RFC 6886 / RFC 6887 | done (`pcp.rs`) |
| Server callback (`OP_CALLBACKREQUEST`) | eMule | done |
| Kad buddy + `KADEMLIA_CALLBACK_REQ` | eMule | done |
| Direct UDP callback (`OP_DIRECTCALLBACKREQ`) | eMule 0.50 | done |
| IPv6 peers, IPv6 server callback | aMule 3.2, eMuleAI, emule-qt, ed2k-server | done |
| LowID hole punch through the server (`0x60`–`0x62`, `OP_NATT_KEEPALIVE`) | ed2k-server 0.9.84 | done |
| NAT-T over QUIC (`0xB2` frames, `EAQC`, `EAQN1`) | eMuleAI; aMule's `docs/NAT_T_Protocol.md` | done for the server hole punch |
| NAT-T over uTP, Kad buddy rendezvous, direct type 6 path, port sweep | eMuleAI, aMule | not yet |

## NAT-T as openmule speaks it

openmule follows aMule's `docs/NAT_T_Protocol.md`, so it works with aMule, eMuleAI and
emule-qt.

- **Announcing.** The login's `CT_EMULE_UDPPORTS` names our UDP port. While we are LowID on
  a server that sets `0x20000` in `OP_IDCHANGE`, we send `OP_NATT_KEEPALIVE` (`E3 9F` and
  our user hash) from the client UDP socket to the server's TCP port + 4 every 60 s. The
  hello carries `CT_MOD_MISCOPTIONS` (`0xAA`) bit `0x10` and a mod name while we are
  firewalled.
- **Asking.** For a LowID source on our server, `OP_LOWID_HOLEPUNCH_REQUEST`
  (`<target id 4><udp port 2>`), at most 8 in flight, each for 30 s. `OP_LOWID_HOLEPUNCH_FAIL`
  releases one.
- **Meeting.** `OP_LOWID_HOLEPUNCH_INFO` names the peer's endpoint and user hash. We drop
  repeats within 10 s and more than 20 a minute we did not ask for, expect that IP, and send
  `OP_HOLEPUNCH` (`C5 A1`) five times, 100 ms apart. When the info answers our request we
  dial; otherwise we wait for the peer's dial.
- **QUIC.** Datagrams are `B2 01` plus the QUIC packet (at most 1222 bytes), obfuscated
  like eD2K client UDP with the peer's user hash when we know our public IP. TLS 1.3,
  ALPN `ed2k-ai-natt-quic-v1`, server name `amule`, a throwaway certificate nobody checks,
  BBR. An inbound Initial is taken only from an IP a rendezvous named in the last 3
  minutes, after a Retry. Each side opens a stream, writes its `EAQN1` proof (37 bytes: the
  magic, its hash, the hash it expects) and then plain eD2K packets, and reads the first
  stream the peer opens. A `CAPS` from an announced peer gets a `CAPS_ACK` naming QUIC.
- **The session** is an ordinary client session; the hello's LowID matches it to the
  source.

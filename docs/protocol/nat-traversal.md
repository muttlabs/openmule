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
| NAT-T over QUIC (`0xB2` frames, `EAQC`, `EAQN1`) | eMuleAI; aMule's `docs/NAT_T_Protocol.md` | done |
| NAT-T over uTP (BEP 29 in `0xB2 00` frames) | eMuleAI, aMule | done |
| Kad buddy rendezvous (`OP_REASKCALLBACKUDP` with `OP_RENDEZVOUS`) | eMuleAI, aMule | done |
| Endpoint hints, direct type 6 rendezvous, port sweep, IPv6 NAT-T | eMuleAI, aMule | not yet |

## NAT-T as openmule speaks it

openmule follows aMule's `docs/NAT_T_Protocol.md`, so it works with aMule, eMuleAI and
emule-qt.

- **Announcing.** The login's `CT_EMULE_UDPPORTS` names our UDP port. While we are LowID on
  a server that sets `0x20000` in `OP_IDCHANGE`, we send `OP_NATT_KEEPALIVE` (`E3 9F` and
  our user hash) from the client UDP socket to the server's TCP port + 4 every 60 s. The
  hello carries `CT_MOD_MISCOPTIONS` (`0xAA`) bits `0x02` (uTP) and `0x10` (QUIC) and a
  mod name while we are firewalled. Firewalled on Kad, our source records' `TAG_ENCRYPTION`
  and our `KADEMLIA_FINDBUDDY_REQ` connect options add `0x80` (uTP) and `0x40` (QUIC).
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
- **Kad buddy rendezvous.** Firewalled on Kad ourselves, for a buddy source (type 3 or 5)
  whose `TAG_ENCRYPTION` names a NAT-T transport we send its buddy, plainly,
  `OP_REASKCALLBACKUDP`: `<buddy id 16><16 zero bytes><A0><our hash 16><options 1><file
  16><our ip 4><udp port 2><hint 1>`, punch the source's Kad endpoint, and dial where its
  punch comes from (its Kad endpoint after 3 s). As a buddy we relay such a request to the
  node we serve as `OP_REASKCALLBACKTCP`: `<requester ip 4><udp port 2>` and the request
  after the buddy id. We relay at most one request every 2 s per requester IP, from at most
  30 IPs a minute. Served by a buddy, we take a relayed request with a NAT-T transport,
  expect the requester and punch toward it. At most 8 rendezvous start per pass.
- **Choosing the transport.** The dialler sends up to three `CAPS`, 500 ms apart, and waits
  1.5 s. An answer naming QUIC and uTP gets QUIC, then uTP; QUIC alone gets QUIC; anything
  else, or no answer, gets uTP first.
- **uTP.** BEP 29 packets in `B2 00` frames, obfuscated like the QUIC ones. A SYN is taken
  only from an IP a rendezvous named. The stream carries plain eD2K packets (the datagrams
  are already obfuscated); the acceptor also takes the RC4 stream handshake. When the peer's
  packets start coming from another port of the same IP, the stream follows them there. Payloads are
  at most 1180 bytes; congestion control is AIMD without selective acks.
- **The session** is an ordinary client session; the hello's LowID or user hash matches it
  to the source.

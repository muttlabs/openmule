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
| Punch schedule and port sweep, endpoint hints (`OP_NATT_ENDPOINT_HINT`), failure frame (`B2 04`) | eMuleAI, aMule | done |
| Direct NAT-T request to a type 6 source (`OP_DIRECTCALLBACKREQ` with NAT-T bits) | emule-qt, aMule | done |
| QUIC over IPv6, IPv6 handoff (`B2 11`, rendezvous extension `0x01`) | emule-qt, aMule | done |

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
  repeats within 10 s and more than 20 a minute we did not ask for, expect that IP, and
  punch it. When the info answers our request we dial; otherwise we wait for the peer's
  dial.
- **Punching.** `OP_HOLEPUNCH` (`C5 A1`) goes to the endpoint five times, 100 ms apart.
  With nothing heard from the peer's address by then, we sweep: one port of the endpoint
  ±16 per 175 ms step, nearest first (1024–65535), the endpoint itself punched before each
  and once more at the end, for NATs that map the peer a few ports away. A sweep is
  allowed once per address every 5 minutes and ten a minute in all. A new schedule for an
  endpoint replaces the old one; a punch, a uTP packet, a QUIC packet or a `CAPS` from the
  peer's address ends it. A dial follows the peer's punch to whatever port it came from.
  A direct request (below) is punched without a sweep, so a forged one costs little.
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
  16><our ip 4><udp port 2><hint 1>`, up to three times 5 s apart, with `0x20` in the
  options to ask for an endpoint hint. We punch the source's Kad endpoint and dial where
  its punch comes from; without one after 3 s we dial the hinted endpoint, then the Kad
  endpoint, 5 s apart. A failure frame from the buddy or the source, a session with it, or
  45 s end the attempt. At most 8 rendezvous start per pass.
- **As a buddy** we relay such a request to the node we serve as `OP_REASKCALLBACKTCP`:
  `<requester ip 4><udp port 2>` and the request after the buddy id, at most one every 2 s
  per requester IP and from 30 IPs a minute. A request we cannot relay gets a failure
  frame: reason 3 when we serve no node, 2 over the budget, 1 when both sides named their
  transports and share none. A relayed request with `0x20` gets `OP_NATT_ENDPOINT_HINT`
  (`C5 AA`, 56 bytes: `<version 1><node hash 16><buddy id 16><file 16><ip 4><udp port
  2><options 1>`, the node's endpoint as its `KADEMLIA_FINDBUDDY_REQ` came from, which its
  NAT keeps) and one punch, obfuscated with the requester's hash when it takes it.
- **Served by a buddy,** we take a relayed request with a NAT-T transport, expect the
  requester and punch toward it; one over our limits gets a failure frame (reason 2).
- **Direct NAT-T request.** A firewalled type 6 source whose `TAG_ENCRYPTION` names a NAT-T
  transport is asked at its Kad endpoint with `OP_DIRECTCALLBACKREQ` (`<tcp port 2><our hash
  16><options 1>`, our transports in the options), up to three times 2 s apart; we punch it
  and dial its punch, or its endpoint after 1 s. As such a source we punch the requester
  instead of dialling its TCP port, within the stock limit of one request a minute per IP
  and the 20-a-minute limit above.
- **Failure frame.** `B2 04`: `<id 16><reason 1>`, the buddy ID from a buddy, the sender's
  hash otherwise; at most one every 3 s per address. Reason 2 (try later) keeps the attempt
  going.
- **IPv6.** QUIC rides the IPv6 client UDP socket too (uTP stays IPv4). Our rendezvous
  request carries the `0x01` extension after the tail, `<type 1><18><ipv6 16><udp port 2>`,
  when we have a global IPv6. Served, we expect and punch such an endpoint and send it the
  handoff frame `B2 11` (`<version 1><flags 07><client id 4><our hash 16><options 40><tcp
  port 2><our ipv6 16>`) every 2 s until it answers or 30 s pass. Requesting, a handoff
  frame from the source we wait for is dialled over QUIC where it came from.
- **Choosing the transport.** The dialler sends up to three `CAPS`, 500 ms apart, and waits
  1.5 s. An answer naming QUIC and uTP gets QUIC, then uTP; QUIC alone gets QUIC; anything
  else, or no answer, gets uTP first.
- **uTP.** BEP 29 packets in `B2 00` frames, obfuscated like the QUIC ones. A SYN is taken
  only from an IP a rendezvous named. The stream carries plain eD2K packets (the datagrams
  are already obfuscated); the acceptor also takes the RC4 stream handshake. When the peer's
  packets start coming from another port of the same IP, the stream follows them there.
  Payloads are at most 1180 bytes. Congestion control is LEDBAT (100 ms queuing delay
  target, halved on loss) with selective acks (extension 1): three packets acked past a
  hole resend it.
- **The session** is an ordinary client session; the hello's LowID or user hash matches it
  to the source.

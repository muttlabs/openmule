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
| NAT callback through the server (`OP_NAT_CALLBACKREQUEST` `0xA6`, `0x37`, `0xA7`) | eserver (Lugdunum) 17.15 | done |
| Wake keepalive (`SRVCAP_WAKE_KEEPALIVE`, `SRV_TCPFLG_PUNCH_WAKE`) | ed2k-server 0.9.85 | done |
| Cross-server NAT callback (`SRV_UDPFLG_FOREIGN_NAT_CALLBACK`) | ed2k-server 0.9.86 | done |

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
  Ports that earlier Kad records of the source named at the same address (up to three
  former endpoints are kept) are the first steps and cost no sweep budget; former
  endpoints at another address get schedules of their own, and a punch from any of them
  counts. Each dial datagram (`CAPS`, QUIC, uTP) to a schedule's endpoint holds every
  schedule at that address on that port for 1 s, so the port stays open for the answer; a
  repeated buddy request punches the endpoint and holds the same way.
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
- **Buddy refresh.** Served, we repeat our `KADEMLIA_FINDBUDDY_REQ` to the buddy, keyed with
  the key its `KADEMLIA_FINDBUDDY_RES` carried (none without one), with every
  `OP_BUDDYPING` and when it relays a rendezvous we act on, never within 45 s of the last.
  As a buddy, a keyed repeat from the node we serve, by user hash and IP, only updates the
  endpoint our hints name; when it moves within 3 s of a hint, that requester gets a second
  hint with the new port. We serve one node, so there are no buddy slots to reserve.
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
- **NAT callback through the server.** The login sets `0x1000` (`SRVCAP_NAT_CALLBACK`) and
  `0x100000` (`SRVCAP_WAKE_KEEPALIVE`) in `CT_SERVER_FLAGS` while NAT-T runs. The callback
  is active for the session only when a 24-byte `OP_IDCHANGE` (with "your port") carries
  TCP flag `0x1000`. For an odd LowID source on that server we send `OP_NAT_CALLBACKREQUEST`
  (`E3 A6`, `<target id 4><our id 4>`) from the client UDP socket to the server's UDP
  obfuscation port, obfuscated the server way: RC4 keyed with MD5 of `<server UDP key 4><6B
  ><random 2>`, sync magic `0x13EF24D5`; the server answers with `A5`. Requests share one
  pacer, a burst of 9 then one a second, keeping the last token for a reverse callback; one
  that brings no session within 5 s is sent again, every 5 s, at most four times. A
  forward (`0x37` over TCP, or a server-way `0xA7` from our server) is punched and dialled,
  QUIC or uTP when it carries a user hash, plain uTP otherwise; we then send our own
  `0xA6` naming the requester, so the server forwards us to it, unless the requester ID is
  0 or the forward answers our own request. Identical forwards within 10 s and more than 20
  a minute are dropped.
- **Server UDP key.** The key comes with the server's status answer and is for the public
  IP we had then; a new public IP makes it stale, and so does learning ours when the key
  came while it was unknown. With our public IP known, the status ping
  goes obfuscated first (`<challenge 4>` and up to 15 random bytes, raw, to TCP port + 12;
  the answer comes server-way keyed with the challenge and always carries the key), plain 20
  s later if unanswered. A plain answer without a key keeps the one we have. When a NAT
  callback waits for a key (our callback server, or a listed cross-server one our LowID
  sources name), checked every 30 s, that server's next ping comes forward to now or 20
  minutes after its last one; such a round never counts as a failure.
- **Wake keepalive.** On a server that also sets `0x100000` (TCP flags, the UDP flags of
  its status answer, or `ST_UDPFLAGS` in its `OP_SERVERIDENT`), every `OP_NATT_KEEPALIVE` goes server-way to the obfuscation UDP
  port once we know the server's UDP key, and one goes with each `0x60`. A `0x37` there is
  a wake: we send the keepalive at 0, 0.5 and 1 s and punch the requester. On a server
  with `0x20000` an `OP_LOWID_HOLEPUNCH_INFO` naming the requester then decides who dials;
  without one in 5 s we dial the NAT callback way. At most 16 wakes wait; a repeat only
  sends the keepalives again.
- **Cross-server NAT callback.** A LowID source whose server is in our list, sets
  `0x100000` in its UDP flags and gave us its UDP key gets `0xA6` `<target id 4><0
  4><crypt 1><our hash 16>` at that server, a burst of 5 then one per 2 s per server, at
  most 30 targets in 10 minutes, each asked once in 10 minutes. The server's 27-byte `0xA7`
  (`<ip 4><udp port 2><target id 4><crypt 1><hash 16>`), taken only from that server, for a
  target we asked in the last 30 s and with the hash we know for it, is punched and
  dialled. As the target, a `0x37` with requester ID 0 on such a server wakes us: we punch
  and wait to be dialled.
- **Source exchange.** A peer whose hello declares a NAT-T transport also gets our LowID
  sources that have a server, with that server in the record; such records are kept.
- **The session** is an ordinary client session; the hello's LowID or user hash matches it
  to the source.

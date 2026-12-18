# Reachability: LowID, callbacks, buddies, NAT traversal

| Mechanism | Who | Status in upstream | openmule plan |
|---|---|---|---|
| UPnP IGD port mapping | eMule (miniupnpc), aMule | stable | M2 (`igd-next` or own minimal client) |
| NAT-PMP / PCP | aMule 3.x (`PCP*`) | new | M2 |
| Server callback (`OP_CALLBACKREQUEST`) | both | stable | M1 |
| Kad buddy + `KADEMLIA_CALLBACK_REQ` | both | stable | M2 |
| Direct UDP callback (`OP_DIRECTCALLBACKREQ`) | eMule 0.50+ | stable | M2 |
| Server-coordinated NAT traversal + uTP hole punching | aMule 3.2 groundwork (off by default), Lugdunum eserver 17.x | experimental | track; M5 |
| IPv6 peers / Kad | aMule 3.2 groundwork | experimental | M5, follow aMule's wire format to stay interoperable |
| QUIC transport | aMule 3.2 groundwork | experimental | evaluate (quinn) after aMule stabilizes |

LowID-to-LowID transfers are impossible without traversal; this is the most
valuable "modern" protocol addition and should be designed jointly with the
aMule developers rather than invented separately.

# Protocol obfuscation

Not encryption: RC4 streams keyed from public data, meant to defeat naive
protocol filtering. Source: `EncryptedStreamSocket.cpp`,
`EncryptedDatagramSocket.cpp` (both carry a long explanatory header comment).

## TCP client ↔ client

```
sendkey_A    = MD5(userhash_B[16] || 34  || random_A[4])
receivekey_A = MD5(userhash_B[16] || 203 || random_A[4])     (B mirrors these)
```
RC4, first 1024 keystream bytes discarded. Handshake:

```
A: marker u8 (≠ any protocol byte, plain) · random_A u32 (plain) ·
   [RC4] magic 0x835E6FC4 · methods_supported u8 · method_preferred u8 ·
   padlen u8 · padding
B: [RC4] magic · method_selected u8 · padlen u8 · padding
```
Method 0 = obfuscation (only one defined). A client only knows B's user
hash from a server/Kad source answer, which is why sources carry crypt flags.

## TCP client ↔ server

Diffie-Hellman over the 768-bit prime `dh768_p`, generator 2, 128-bit
exponents. Client sends `marker · g^a (96 bytes) · 0..15 random`; server
answers `g^b · [RC4] magic · methods · padding`. Keys are
`MD5(S[96] || 34)` / `MD5(S[96] || 203)`.

## UDP

8-byte overhead (16 for Kad): `marker · random u16 · [RC4] magic u32 ·
padlen u8 · padding [· receiver_key u32 · sender_key u32 (Kad)]`.
The 1024-byte discard is skipped for UDP.

| Peer | Key material |
|---|---|
| ed2k client | `MD5(userhash[16] · ip[4] · 91 · random[2])` |
| server | `MD5(base_key[4] · 0x6B · random[2])` to the server, `0xA5` from it (base key from `ST_UDPKEY`) |
| Kad request | `MD5(target_kad_id[16] · random[2])` |
| Kad answer | `MD5(receiver_verify_key[4] · random[2])` |

Magic values: client `0x395F2EC1`, server `0x13EF24D5`. The low bits of
the marker hint which key to try first (ed2k vs Kad id vs Kad verify key).

## Test vectors

aMule ships vectors and a Python model (`unittests/tests/RC4Test.cpp`,
`Ed2kObfuscation.py`, `EncryptedDatagramSocketTest.cpp`); use them when
implementing `openmule-net`.

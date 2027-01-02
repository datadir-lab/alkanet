# Relay protocol, version 1

A client sends a request, and the relay answers with one response. Each has a 4-byte length in front, at
most 80,200. Numbers are big-endian, and "sized" means a 4-byte length followed by that many bytes. The
reference is `src/relays/core`.

Every request and response starts with the version, `1`, and its kind, one byte each.

| Request | Kind | Content |
|---|---|---|
| Open a mailbox | 1 | Address (32), secret (32) |
| Drop off an envelope | 2 | Envelope (sized) |
| Next envelope | 3 | Address (32), secret (32), then `0`, or `1` and the number of the finished envelope (8) |
| Show a card, or take it down if it is empty | 4 | Address (32), secret (32), card (sized) |
| Look at a card | 5 | Address (32) |
| Join a call | 6 | Meeting token (32) |

| Response | Kind | Content |
|---|---|---|
| Done | 1 | |
| Envelope | 2 | Number (8), envelope (sized) |
| Empty | 3 | |
| No access: no such mailbox, a wrong secret, or no card | 4 | |
| Full | 5 | |
| Expired | 6 | |
| Malformed | 7 | |
| Card | 8 | Card (sized) |
| Met: the other side of the call arrived | 9 | |

- The first request for an unused address creates the mailbox and sets its secret.
- An envelope is deleted when its reader finishes it, when it expires, or after 14 days by default.
- Dropping off the same envelope again while it waits changes nothing, so clients can safely repeat.
- The number of an envelope is at least the time in milliseconds since 1970, and never repeats.

- A card is replaced by the next one, and deleted after 14 days by default. Relays do not check cards.

## Moving to another relay

A client that moves to another relay (ADR-0073) uses nothing new here. It opens a mailbox at the new relay with
`Open` for each device that writes to it, and tells that device only after `Done`. It keeps asking for `Next` at
the old mailbox until an envelope arrived in the new one and the old one answered `Empty`. Then it stops.

## Public addresses

See [ADR-0038](../adr/0038-public-addresses-show-weekly-keys.md). The reference is `src/identity/core/src/public.rs` and
`card.rs`.

A public address is `alkanet-public:` and the URL-safe Base64 of: version `1` (1), address of the mailbox (32), relay
(sized), account (sized).

A card is: version `1` (1), proof of the account (sized), address of the mailbox (32), time in milliseconds since 1970
(8), public keys (sized), signature (sized). The device that owns the keys signs `Alkanet public card 1` (sized), the
account (sized), the address, the time and the keys. A card counts for 14 days.

The first message to a public address is a hello, like after an invite. Whoever is accepted gets a hello with the
address of a mailbox that is only for them, then the account, and writes only there.

## Encryption

Both are encrypted ([ADR-0027](../adr/0027-requests-to-relays-are-encrypted.md)). The reference is
`src/crypto/adapters/signal/src/requests.rs`.

An address is `host:port#key`, or `host:port,onion:port#key`. The key is a Curve25519 public key, as 64 digits from
`0` to `f`.

| Encrypted request | Bytes |
|---|---|
| Version, `1` | 1 |
| Algorithms, `1`: HPKE base mode with X25519, HKDF-SHA256 and AES-256-GCM | 1 |
| HPKE encapsulated key | 32 |
| HPKE ciphertext of a new random key (32) and the request. `info` is `Alkanet relay request 1`, `aad` is the byte `1` | |

| Encrypted answer | Bytes |
|---|---|
| Version, `1` | 1 |
| Random nonce | 12 |
| AES-256-GCM ciphertext and tag (16), with the key from the request. `aad` is `Alkanet relay answer 1` | |

- A relay closes the connection without an answer if it cannot open a request.
- A client treats an answer that it cannot open as none.

## Calls

A call is two connections that bring the same meeting token (ADR-0069). The caller chose it at random and sent it
to the other side inside the chat. The request is encrypted like every other.

1. The first side sends "join a call" and waits, at most 5 minutes. Then the relay answers "expired".
2. The second side sends the same token. The relay answers "met" to both, and from then on each connection
   carries only frames of the call, 188 bytes each, without a length in front. The relay copies them to the
   other side. They are sealed end to end, and the relay cannot read them.
3. A token works once. Another frame size, more frames than the pace allows, a call longer than
   4 hours by default, or either side leaving ends the call for both. The pace is a bucket for each side: it
   starts full with 750 frames (10 seconds), fills with 75 frames a second and never holds more than 750, and
   each frame takes one. So a side that Tor held back for a few seconds may send what it held at once, but no
   side sends more than 75 frames a second for long. A frame that finds the bucket empty ends the call.
4. The relay keeps calls only in memory, and logs no token, time or party. Older relays answer "malformed".

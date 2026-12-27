# 0027. Requests to relays are encrypted to the relay's key

- **Status:** Accepted
- **Date:** 2026-12-27
- **Enforced by:** `attacks_on_the_way_to_a_relay_are_tested`

## Context

A request contains the secret of a mailbox. Whoever reads it can fetch and delete the messages there. Requests
were not encrypted: in fast mode the whole network on the way could read them, and in private mode the Tor
program could. [ADR-0026](0026-tor-only-to-onion-relays.md) said that this program learns only which relays we
use, which was wrong.

## Decision

- Every relay has a Curve25519 key. It is part of the relay's address, as in `relay.example:4600#<64 digits>`.
- A request is encrypted to this key with HPKE (RFC 9180), from Signal's library. It brings a new random key,
  with which the relay encrypts its answer (AES-256-GCM). Oblivious HTTP (RFC 9458) works in a similar way.
- Nothing leads to a relay without a whole key. Messages to it wait ([ADR-0013](0013-messages-wait.md)).
- Anyone can repeat a request without reading it, so repeating one must do no harm. The numbers of envelopes
  never repeat, also not after a restart.
- A relay reads its secret key from its environment. It writes no file, so
  [ADR-0021](0021-saved-data-is-sealed.md) stays as it is.

## Consequences

- No new outside crate is needed.
- Addresses of relays are long. People copy them, as with onion addresses.
- A relay that loses its key is lost for everyone who uses it, until they can
  [change their relay](https://github.com/datadir-lab/alkanet/issues/116).
- Whoever steals the key of a relay can read earlier recorded requests, and so can a future quantum computer. They
  contain addresses and secrets of mailboxes, but no readable messages.
- The size of a request still shows whether it carries a message.
- Test chats made before this decision cannot continue, because their relay addresses have no key.

## Alternatives

- **TLS with certificates.** Rejected. It needs names and authorities, and many more crates.
- **TLS or Noise with the relay's key.** Rejected for now. Both keep a connection for several requests, but ours
  use a new one each time, and both need new crates.
- **Leave it to the onion service.** Rejected, because the Tor program sees everything, and fast mode has none.
- **A post-quantum key in the address.** Rejected for now, because it is about 40 times longer. See
  [#110](https://github.com/datadir-lab/alkanet/issues/110).

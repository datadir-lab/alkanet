# Routes

## Purpose

Decides which route may carry a message, and lets it wait when none may.

## Public interface

- `Mode`: how messages travel, ordered by protection.
- `Queue`: waiting messages with the protection each one needs.
- `address` and `key`: which address of a relay belongs to a route, and the key of the relay. Without a key, no
  route leads there ([ADR-0027](../../docs/adr/0027-requests-to-relays-are-encrypted.md)).
- `call_address`: the only address a call may use, the relay's onion address. `Tor::join_call` joins a call there
  on a lane of its own ([ADR-0061](../../docs/adr/0061-calls-go-through-tor-with-a-constant-size.md)).
- `adapters/tor`: `Tor`, for `Mode::Private`. `Tor::own` starts the program of the
  [Tor plugin](../../plugins/tor/README.md), and `Tor::new` uses one that already runs.
- `adapters/direct`: a TCP connection for `Mode::Fast`. The relay sees the IP address.

## Rules

- Messages wait instead of using a weaker route ([ADR-0013](../../docs/adr/0013-messages-wait.md)).
- Private mode uses only onion services, and a separate path for each mailbox
  ([ADR-0026](../../docs/adr/0026-tor-only-to-onion-relays.md)).
- Only the pinned Tor program is ever started ([ADR-0029](../../docs/adr/0029-the-tor-plugin-brings-a-pinned-program.md)).
- The protection of a waiting message can be raised, never lowered.
- Adapters report failure. They never try another route themselves.
- Calls go only through Tor, whatever the mode of the chat. `adapters/direct` has no way to carry them.

## Tests

`cargo test --package alkanet-routes-core --package alkanet-routes-direct --package alkanet-routes-tor`.
`cargo test --package e2e-tests --test tor` lets two devices talk through a pretended Tor.
`cargo test --package tor-tests` does it with the real one, on a private network.

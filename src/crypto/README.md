# Crypto

## Purpose

The only place with cryptographic code. Everything else uses the interface in `core`.

## Public interface

- `Sessions`: starts sessions, and seals and opens messages.
- `Identity`: the public key of a device.
- `adapters/signal`: `SignalSessions`, with Signal's library, and `SystemRandom`.
- `Random` and `Moment`: randomness and time, passed in so that simulations can be repeated.

## Rules

- We never write our own algorithms. Adapters wrap libraries that others have studied.
- Errors and logs say nothing about keys or content.
- There is no way to send without encryption.
- Changes here need an owner's approval.

## Tests

`cargo test --package alkanet-crypto-core`. The promises are tested in
`adapters/signal/tests/sessions.rs`: `cargo test --package alkanet-crypto-signal`.

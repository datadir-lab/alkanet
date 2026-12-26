# Crypto

## Purpose

The only place with cryptographic code. Everything else uses the interface in `core`.

## Public interface

- `Sessions`: starts sessions, and seals and opens messages.
- `Identity`: the public key of a device.
- `Random` and `Moment`: randomness and time, passed in so that simulations can be repeated.

## Rules

- We never write our own algorithms. Adapters wrap libraries that others have studied.
- Errors and logs say nothing about keys or content.
- There is no way to send without encryption.
- Changes here need an owner's approval.

## Tests

`cargo test --package alkanet-crypto-core`. Adapters have their own tests.

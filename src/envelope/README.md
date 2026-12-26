# Envelope

## Purpose

The bytes that travel between devices, and nothing about how they are encrypted or sent.

## Public interface

- `Event` and `Body`: what was said or done. `encode` also pads it.
- `Envelope` and `Address`: what relays and routes see.
- `Reader` and `Writer`: the building blocks, for other formats such as the relay protocol.

## Rules

- Everything that is decoded is untrusted. Decoding never panics, and accepts exactly one form.
- Unknown versions are rejected. Unknown kinds of events show their fallback text.
- An envelope never names a sender, recipient or chat.
- A change to the bytes needs a new version, new test vectors and an owner's approval.

## Tests

`cargo test --package alkanet-envelope-core`. `tests/vectors.rs` holds the committed bytes.

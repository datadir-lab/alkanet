# Calls

## Purpose

Voice calls between two contacts, without telling more than the chat already tells: no IP address to the contact, no
words through packet sizes, and no ringing from strangers
([ADR-0062](../../docs/adr/0062-calls-go-through-tor-with-a-constant-size.md)).

## Public interface

- `Signal`: the offer, the answer and the hang-up, which travel as chat messages.
- `Calling`: our offer until it is answered or `RING_MS` (5 minutes) is over. `Calling::answered` gives a `Running` call.
- `admit`: whether an offer may ring, as `Ringing`. `Ringing::accept` gives a `Running` call and the answer.
- `Running`: the two secrets for the keys in `src/crypto/adapters/calls`, and the token for the relay.
- `Pacer`, `FrameSender`, `FrameReceiver`: frames of 20 ms, all of one size, at one pace.
- `adapters/line`: `Line` runs a call over a `Connection` (the Tor stream to the relay), taking blocks from a
  `Microphone` and giving them to a `Speaker`. It stops when dropped.

## Rules

- Only an accepted contact for whom the person allowed calls can ring. Anything else is dropped, and nothing is shown.
- Ringing and declining send nothing back.
- Every frame has the size `WIRE_FRAME` and leaves every `FRAME_MS`, also in silence.
- A frame is played only if its counter is newer than the last one played.
- Secrets are erased from memory when a call ends. No I/O, clock or randomness here
  ([ADR-0011](../../docs/adr/0011-core-does-no-io.md)).

## Tests

`cargo test --package alkanet-calls-core`. Attacks on frames with the real keys:
`cargo test --package alkanet-crypto-calls`. A call over a connection: `cargo test --package alkanet-calls-line`.

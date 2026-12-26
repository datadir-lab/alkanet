# 0016. Signal's library encrypts one-to-one chats

- **Status:** Accepted
- **Date:** 2026-12-26
- **Enforced by:** `only_the_crypto_slice_uses_cryptographic_crates`

## Context

One-to-one chats need forward secrecy, recovery after a stolen key, and protection against future quantum
computers. We do not write our own algorithms. The research is in
[docs/research/01](../research/README.md).

## Decision

- `src/crypto/adapters/signal` wraps `libsignal-protocol`, release v0.110.0, pinned by commit.
- The rest of the code sees only the `Sessions` interface in `src/crypto/core`.
- Every message is also wrapped with HPKE (RFC 9180), from the same library, to the recipient's identity
  key. Otherwise relays would see the sender's key and a counter.
- Published keys work for one person, and the private part is deleted when it is used.
- Only `src/crypto` may depend on cryptographic crates.

## Consequences

- The library is licensed under the AGPL, version 3 only. Our own code stays under "version 3 or later", but
  an app that contains the library can be passed on only under version 3.
- The wrapping hides metadata only. It has no forward secrecy and no post-quantum protection. The message
  inside has both.
- The library brings about 150 crates and needs `protoc` to build. `core` crates do not use it.
- Signal does not promise a stable interface to others, so updates can need work.
- Our use of the library has not been reviewed from outside. That is
  [#52](https://github.com/datadir-lab/alkanet/issues/52), and we do not call Alkanet secure before it.

## Alternatives

- **vodozemac.** Rejected for now, because it has no post-quantum protection.
- **MLS for two people.** Rejected, because it is made for groups. Groups are decided in
  [#17](https://github.com/datadir-lab/alkanet/issues/17).
- **Signal's own way to hide the sender.** Rejected, because it needs a server that certifies accounts.

# Crypto

## Purpose

The only place with cryptographic code. Everything else uses the interface in `core`.

## Public interface

- `Sessions`: starts sessions, and seals and opens messages.
- `Identity`: the public key of a device.
- `adapters/signal`: `SignalSessions`, with Signal's library, and `SystemRandom`.
- `Signer`, `IdentitySigner`, `Verifier`: signatures for statements about accounts. `adapters/signal` has them as
  `SigningKey` and `Signatures` ([ADR-0024](../../docs/adr/0024-two-signatures-for-accounts.md)).
- `PhraseCheck` and `PhraseKey`: the checksum of a recovery phrase and the key it gives, with HKDF-SHA256.
  `adapters/signal` has them on `Signatures` and `SigningKey`
  ([ADR-0068](../../docs/adr/0068-the-recovery-phrase-is-12-words-from-the-eff-list.md)).
- `RequestSealer`: encrypts requests to relays and opens their answers. `adapters/signal` has it as `Requests`, and
  `RelayIdentity` for the relay ([ADR-0027](../../docs/adr/0027-requests-to-relays-are-encrypted.md)).
- `sha256` in `adapters/signal`: to compare a file with a known hash.
- `Vault`: seals what is saved, with a separate key for each `Drawer`.
- `adapters/vault`: `PassphraseVault`, which a passphrase opens.
- `FrameSealer`, `FrameOpener` and `Side`: the frames of one call. `adapters/calls` has them, with one key for each
  direction ([ADR-0069](../../docs/adr/0069-calls-go-through-tor-with-a-constant-size.md)).
- `Random` and `Moment`: randomness and time, passed in so that simulations can be repeated.
- `Secret`: private bytes, read only with `Secret::expose`. `AnswerKey` follows the same rules.

## Rules

- We never write our own algorithms. Adapters wrap libraries that others have studied.
- Errors and logs say nothing about keys or content.
- There is no way to send without encryption.
- A person we have a session with cannot start a second one, except with a new invite.
- `Sessions::save` returns private keys. Only a `Vault` may keep them
  ([ADR-0021](../../docs/adr/0021-saved-data-is-sealed.md)).
- Secrets are a `Secret` or another type that cannot be copied, compared or printed, and is erased when dropped
  ([ADR-0059](../../docs/adr/0059-secrets-cannot-be-copied-or-printed.md)).
- [LIBRARIES.md](LIBRARIES.md) names every primitive, its library, how far it was checked, and why we chose it.
- Changes here need an owner's approval.

## Tests

`cargo test --package alkanet-crypto-core`, including `compile_fail` examples that show that secrets cannot be
cloned, compared or printed, and `tests/secrets.rs`. The promises are tested in
`adapters/signal/tests/sessions.rs`: `cargo test --package alkanet-crypto-signal`.
`adapters/signal/tests/signatures.rs` attacks signatures, and checks one that another implementation made.
`adapters/signal/tests/requests.rs` attacks requests on their way to a relay.
`adapters/calls/tests/frames.rs` attacks the frames of a call.
`adapters/vault/tests/vault.rs` also opens data that another implementation sealed.

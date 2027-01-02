# 0063. Secrets cannot be copied or printed

- **Status:** Accepted
- **Date:** 2026-12-31
- **Enforced by:** `secrets_cannot_be_copied_or_printed`, `secret_types_are_tested`

## Context

Private keys, sessions and the keys of answers from relays (ADR-0027) passed through the code as plain `Vec<u8>` or
as types that could be cloned, compared and read. Every copy is one more place in memory that a crash dump, swap or a
bug can show, and a comparison with `==` takes longer the more bytes match. A log line with `{:?}` could print a key.

## Decision

- `src/crypto/core` has one type for secret bytes, `Secret`. It erases its bytes when dropped, with the `zeroize`
  crate. It has no `Clone`, `Copy`, `PartialEq`, `Display` or `Serialize`. Its `Debug` prints only `Secret(..)`. The
  bytes are reachable only through `Secret::expose`.
- `AccountKey::save`, `Sessions::save` and `Sessions::save_session` return a `Secret`. Callers hand its bytes to the
  `Vault` (ADR-0021) and keep no copy of their own.
- `AnswerKey` follows the same rules: a private field, erased when dropped, read only with `AnswerKey::expose`.
- The secret types of the adapters, `SigningKey`, `RelayIdentity`, `PassphraseVault` and `SignalSessions`, have no
  `Clone` and no `Debug`. `RelayIdentity::save` returns bytes that are erased when dropped, and the relay prints the
  key from them without copying it out first.
- A public type in `src/crypto` whose name has the word `Key`, `Secret` or `Signing` derives none of `Clone`, `Copy` and
  `Debug`. Only public keys may: `Identity`, `PublicKey` and `RelayKey`, each with its reason in
  `tests/architecture/src/secret.rs`.

## Consequences

- `secrets_cannot_be_copied_or_printed` fails when such a type derives `Clone`, `Copy` or `Debug`.
- `secret_types_are_tested` requires `secrets_show_none_of_their_bytes` in `src/crypto/core/tests/secrets.rs`, which
  prints each secret type with `{:?}` and finds none of its bytes, and `compile_fail` examples in
  `src/crypto/core/src/secret.rs` and `requests.rs`, which show that cloning, copying, comparing and printing with
  `{}` do not compile.
- Erasing is best effort. The compiler, the allocator, swap and Signal's library can keep copies; the library returns
  saved records as `Vec<u8>`, and we wrap them at once. A running app holds its keys in memory (ADR-0049).
- What is saved is still written into a plain buffer before the `Vault` seals it. Erasing that buffer too is a
  follow-up.
- No saved or sent format changes.

## Alternatives

- **The `secrecy` crate.** Rejected for now: `zeroize` alone does the erasing, and our type is a few lines with the
  rules we want, such as no way to clone at all.
- **Only a review rule.** Rejected, because the compiler and a test can keep it without anybody remembering.

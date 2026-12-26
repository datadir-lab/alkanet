# 0024. Accounts sign with two methods, and both count

- **Status:** Accepted
- **Date:** 2026-12-26
- **Enforced by:** `attacks_on_account_signatures_are_tested`

## Context

An account can last for many years, and its signatures decide who may read new messages
([ADR-0022](0022-one-account-separate-devices.md)). A quantum computer could forge Curve25519 signatures.
Post-quantum methods are new, and a flaw in one or in its code would not be surprising.

## Decision

- Recovery keys and main devices sign with Curve25519 (XEdDSA) and with ML-DSA-65 (FIPS 204). A signature counts
  only if both are valid.
- Curve25519 comes from Signal's library. ML-DSA-65 comes from the crate `libcrux-ml-dsa`, whose makers also wrote
  the ML-KEM that Signal's library uses.
- A public key is the SHA-256 hash of both keys, 32 bytes long. The keys themselves are part of each signature.
- Both methods sign the same bytes: a fixed text for this purpose, the hash, and the statement.
- Curve25519 keys that have a second form, or accept signatures that nobody made, are refused.
- A device agrees to join an account with this kind of key, and also with the identity key of its sessions. The
  latter is only Curve25519, because Signal's protocol has no other.

## Consequences

- A signature has 5357 bytes. An account with one device needs about 16 KB to be proved, and an invite only 32
  bytes for the account.
- A long history of replaced phrases and main devices does not fit into one message. Sending it in parts belongs
  to [#104](https://github.com/datadir-lab/alkanet/issues/104).
- `libcrux-ml-dsa` is at version 0.0.x, and only parts of it are formally verified. If it fails, Curve25519 still protects.
- A quantum computer could still pretend to be a device inside a chat, because sessions identify devices with
  Curve25519 only. Reading recorded messages is prevented by ML-KEM.
- Combining the two is our own design, although a simple one. It belongs to the review in
  [#52](https://github.com/datadir-lab/alkanet/issues/52).

## Alternatives

- **Only Curve25519.** Rejected, because accounts would have to be replaced one day, together with every safety
  number.
- **Only ML-DSA.** Rejected, because a flaw in it would be enough to take over every account.
- **SLH-DSA instead of ML-DSA.** It relies on less, but its signatures have 8 to 50 KB.
- **Full keys instead of a hash.** Rejected, because each key would be sent several times, and an invite would not
  fit into a QR code.

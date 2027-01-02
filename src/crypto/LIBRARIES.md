# Cryptographic libraries

Which library does what in `src/crypto`, how far others have checked it, and why we chose it. We write no
primitives of our own (ADR-0016). Facts were checked on 2026-12-31 at the links given; check them again before
relying on them, and update this page with every version change in `Cargo.toml` or `Cargo.lock`.

**Unaudited, said plainly.** Passing tests is not a security review.

- Signal's library (`libsignal-protocol`, `signal-crypto`) has no public audit of its own, and our use of it has
  not been reviewed from outside ([ADR-0016](../../docs/adr/0016-signal-library-for-chats.md),
  [#52](https://github.com/datadir-lab/alkanet/issues/52)). Its protocols are well studied; its code is not audited.
- `aes-gcm-siv` has no audit of its own. NCC Group reviewed its AES and POLYVAL parts in 2020, as part of a review
  of `aes-gcm`.
- `argon2` has no audit.
- `libcrux-ml-dsa` is only partly verified. In 2026, four public advisories reported flaws in how it checks
  signatures, so its proofs do not cover everything that matters.
- `sha2`, `hkdf`, `hpke-rs` and `getrandom` state no audit.

## Primitives

| Primitive | Purpose here | Crate, pinned version | Licence | Audit or verification | Why chosen | Rejected alternative |
|---|---|---|---|---|---|---|
| X25519 and XEdDSA (Curve25519) | Identity keys, key agreement, identity signatures, half of account signatures (ADR-0024) | `curve25519-dalek` 5.1.0 and `x25519-dalek` 3.0.0, through `libsignal-core` (libsignal v0.110.0) | BSD-3-Clause | [Quarkslab, 2019](https://blog.quarkslab.com/security-audit-of-dalek-libraries.html): minor findings; not re-audited since. Wrong results on AVX-512 fixed in 5.1.0 ([RUSTSEC-2026-0620](https://rustsec.org/advisories/RUSTSEC-2026-0620.html)) | What Signal's library uses; widely used in Rust | Our own Curve25519 code (ADR-0016) |
| PQXDH with ML-KEM-1024 | Starting a session with someone's published keys | `libsignal-protocol` (libsignal v0.110.0, commit `8e12b152`), ML-KEM from `libcrux-ml-kem` 0.0.13 | AGPL-3.0-only; libcrux Apache-2.0 | libsignal: no public audit ([#52](https://github.com/datadir-lab/alkanet/issues/52)); PQXDH has a proof ([2024/702](https://eprint.iacr.org/2024/702)). ML-KEM: arithmetic, NTT, serialization and generic code verified with hax and F* ([README](https://github.com/cryspen/libcrux/blob/main/libcrux-ml-kem/README.md)) | Hybrid protection against future quantum computers, best studied design ([research 01](../../docs/research/01-encryption.md)) | vodozemac (Olm): no post-quantum protection |
| Double ratchet with SPQR | Forward secrecy and recovery after a stolen key, in every session | `libsignal-protocol` (as above), `spqr` 1.7.1 | AGPL-3.0-only | No public audit; SPQR is machine-checked free of panics and has ProVerif models ([SPQR README](https://github.com/signalapp/SparsePostQuantumRatchet)); Triple Ratchet analysis ([2025/078](https://eprint.iacr.org/2025/078)) | The only Rust post-quantum ratchet in use at scale | MLS for two people: made for groups ([#17](https://github.com/datadir-lab/alkanet/issues/17)) |
| HPKE (RFC 9180) | Wrapping every message to the recipient (ADR-0016), requests to relays (ADR-0027) | `signal-crypto` (libsignal v0.110.0) on `hpke-rs` 0.8.3, with a provider inside `signal-crypto` | AGPL-3.0-only; hpke-rs MPL-2.0 | No audit stated ([hpke-rs](https://github.com/cryspen/hpke-rs)) | Comes with Signal's library, so no second implementation of Curve25519 | A second HPKE crate: more code, same primitives |
| AES-256-GCM | Answers from relays (ADR-0027) | `signal-crypto` (libsignal v0.110.0) on `aes` 0.9.4 and `ghash` 0.6.0 | AGPL-3.0-only; RustCrypto MIT OR Apache-2.0 | [NCC Group, 2020](https://www.nccgroup.com/research/public-report-rustcrypto-aesgcm-and-chacha20pluspoly1305-implementation-review/) reviewed RustCrypto `aes-gcm` and its AES code: no significant findings; Signal's wrapper not audited | Already in Signal's library, the same as Oblivious HTTP (RFC 9458) | ChaCha20-Poly1305: one more crate for the same job |
| AES-256-GCM-SIV (RFC 8452) | Sealing saved data (ADR-0021), and the frames of calls (ADR-0069) | `aes-gcm-siv` 0.12.1 | MIT OR Apache-2.0 | None of its own: "No security audits of this crate have ever been performed"; NCC Group (2020) reviewed its AES and POLYVAL parts ([README](https://github.com/RustCrypto/AEADs/blob/master/aes-gcm-siv/README.md)). No RustSec advisory found | A repeated random nonce shows only that two contents are equal | AES-256-GCM: a repeated nonce leaks the key for forging |
| Argon2id (RFC 9106) | Turning the passphrase into a key (ADR-0021) | `argon2` 0.6.0 | MIT OR Apache-2.0 | No audit; the README states none ([README](https://github.com/RustCrypto/password-hashes/blob/master/argon2/README.md)) | The RFC's choice against guessing with many processors; pure Rust | scrypt and PBKDF2: weaker against such guessing |
| ML-DSA-65 (FIPS 204) | The post-quantum half of account signatures (ADR-0024) | `libcrux-ml-dsa` 0.0.13 | Apache-2.0 | Field arithmetic, NTT and serialization verified with hax and F*, not the whole signing and checking ([README](https://github.com/cryspen/libcrux/blob/main/libcrux-ml-dsa/README.md)). 2026 advisories: [RUSTSEC-2026-0076](https://rustsec.org/advisories/RUSTSEC-2026-0076.html) (a panic while checking), [RUSTSEC-2026-0077](https://rustsec.org/advisories/RUSTSEC-2026-0077.html) (a wrong norm check), [RUSTSEC-2026-0125](https://rustsec.org/advisories/RUSTSEC-2026-0125.html) (an AVX2 edge case in checking), [RUSTSEC-2026-0126](https://rustsec.org/advisories/RUSTSEC-2026-0126.html) (values not fully reduced on AVX2) | Same makers as the ML-KEM in Signal's library. Curve25519 still protects if it fails | RustCrypto `ml-dsa`: never audited, and had a timing leak in 2026 |
| HKDF with SHA-256 (RFC 5869) | The keys of a call from its shared secret (ADR-0069), and the key from the recovery phrase (ADR-0068, proposed) | `hkdf` 0.13.0 | MIT OR Apache-2.0 | No audit known to us; none is stated in its [repository](https://github.com/RustCrypto/KDFs) | Small and standard; the same construction Signal's library uses inside | Our own key derivation from a hash: writing our own primitive (ADR-0016) |
| SHA-256 | The short form of an account's public keys, checking files against a known hash | `sha2` 0.11.3 | MIT OR Apache-2.0 | No audit stated ([README](https://github.com/RustCrypto/hashes/blob/master/sha2/README.md)) | Small, widely used, already a dependency of Signal's library | SHA-3: no need, and less common in our dependencies |
| System randomness | All keys and nonces, through `SystemRandom` | `getrandom` 0.4.4 | MIT OR Apache-2.0 | No audit stated. It asks the system: `getrandom` on Linux, `ProcessPrng` on Windows, `CCRandomGenerateBytes` on macOS ([docs](https://docs.rs/getrandom/0.4.4/getrandom/)) | No random generator of our own in between | A seeded generator in user space: one more thing that can fail |

## Secrets in memory

Private keys and sessions leave this slice only as `Secret`, which cannot be copied or printed and is erased when
dropped ([ADR-0063](../../docs/adr/0063-secrets-cannot-be-copied-or-printed.md)). Erasing uses `zeroize` 1.9.2
(Apache-2.0 OR MIT), and is best effort.

The system keychain (`keyring-core` 1.1.1, MIT OR Apache-2.0) can keep the key that opens the chats (ADR-0070). It adds no
primitive of its own: the system protects the entry, and how well depends on the system.

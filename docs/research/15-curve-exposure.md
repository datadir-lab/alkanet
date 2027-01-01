# 15. Exposure to the December 2026 elliptic-curve announcement

Date: 2026-12-31. Review again by 2027-01-31. Status: research. It answers the open question on elliptic curves
in section 15 of [the architecture spec](../specs/2026-12-25-architecture-design.md), and
[#13](https://github.com/datadir-lab/alkanet/issues/13).

**How to read this.** Statements with a link were read at the source, unless tagged:

- **[Inference]** our reasoning, not a sourced fact.
- **[Secondary]** read in reporting about a source, not in the source itself.
- **[Unverified]** could not be confirmed.

This file does not guess which algorithm is affected. It says what each case would break: Curve25519 falling to
a classical attack, and a large quantum computer. Nothing here says that Curve25519 is broken, or that it is safe.
Every row was checked against the code of `main` at `c18035aff`.

## What is published

| Date (2026) | What | Source |
|---|---|---|
| 28 Oct | A paper (Akshima, Bacho, Huang) beats Pollard's rho for elliptic-curve discrete logs asymptotically. Its own estimate puts the crossover "far beyond the group sizes of deployed curves such as NIST P-256, NIST P-521, and Ed25519" **[Secondary]**: the page refused automated access, read in search excerpts | [ePrint 2026/3187](https://eprint.iacr.org/2026/3187) |
| 30 Nov | A quantum attack on some module lattices costs far more than 2^1000 operations, even for ML-KEM-512. Independent cryptographers say keep moving to ML-KEM and ML-DSA, and "encourage hybrids" | [CIRG statement 1](https://cirg.org/statements/1/) |
| 2 Dec | The NSA tells owners of national-security systems to move to post-quantum cryptography at once. Its inventory list names elliptic curves other than P-384 and P-521, and EdDSA **[Secondary]**: the NSA pages refused automated access | Quoted by [Valsorda](https://words.filippo.io/nsa-advisory/) and [Café Security](https://research.cafesecurity.com/pqc/december-2026) |
| 4 Dec | Menezes guesses that P-256 would give about 85 bits of security **[Secondary]** | [Madden](https://neilmadden.blog/2026/12/04/is-elliptic-curve-crypto-broken/) |
| 4 Dec | Joyce: "There is no break of RSA. Elliptic curve crypt is still solid" **[Secondary]** | [CyberScoop](https://cyberscoop.com/nist-post-quantum-encryption-standards-deprecation-timeline/) |
| 5 Dec | Anthropic and OpenAI say that they found weaknesses "in the underlying mathematics" of some deployed cryptography, and that NIST's post-quantum standards are not affected. No algorithm is named | [Joint statement](https://www.anthropic.com/news/joint-statement-cryptography) |
| 8 Dec | The New York Times reports elliptic curves. One source says that only "a weaker version" may be affected **[Secondary]** | [The Block](https://www.theblock.co/news/web3/2026-12-08-anthropic-openai-weakness-elliptic-curve-cryptography-nyt-451185) |
| 8 Dec | Tor Browser 16.0.4 brings Tor 0.4.9.18 and OpenSSL 3.5.10 | [Tor blog](https://blog.torproject.org/new-release-tor-browser-1604/) |
| 16 Dec | A Tsinghua preprint claims L[1/2] time. Reporting puts it at about 2^151 operations for a 256-bit curve, slower than Pollard's rho at about 2^128 **[Secondary]**. Ruffing puts the crossover of such attacks above 20,000 bits **[Secondary]** | [Crypto Briefing](https://cryptobriefing.com/kaiyi-zhang-ai-elliptic-curve-algorithm/), [PostQuantum](https://postquantum.com/security-pqc/subexponential-ecdlp-attacks/) |
| 17 Dec | hpke-rs 0.8.3 is released. It offers X-Wing (draft 06), a hybrid of X25519 and ML-KEM-768 | [docs.rs](https://docs.rs/crate/hpke-rs/latest) |
| 24 Dec | Matrix's crypto team works on PQXDH "as a priority given the developments" | [Matrix](https://matrix.org/blog/2026/12/24/metadata-private-matrix/) |
| 31 Dec | No statement by the Tor Project or Signal about the announcement was found | Searches on 31 Dec |

### How people read it

- Valsorda reads the NSA list as: 256-bit curves, Curve25519 included, are "likely broken or significantly weaker
  than we thought". He calls it his own inference ([source](https://words.filippo.io/nsa-advisory/)).
- Café Security puts 70% on a faster classical attack on 256-bit curves, also as its inference, and recommends
  hybrid key exchange now either way ([source](https://research.cafesecurity.com/pqc/december-2026)).
- Ivezic believes 256-bit curves are broken, but "can't prove it". Nick and Kobeissi answer that they may be
  weakened without being broken ([PostQuantum](https://postquantum.com/security-pqc/256-bit-elliptic-curves-broken/), updated 31 Dec).
- Nobody official has named a curve. The published preprints are asymptotic and do not threaten 256-bit curves.
- Symmetric cryptography and hashes (AES, SHA-256, Argon2) are not part of any claim.

## Where we use public-key cryptography

"Classical" means: Curve25519 falls to an attack without a quantum computer. "Quantum" means: a large quantum
computer exists. In both cases the attacker may also hold recordings made today.

| # | Where | Algorithm | Library and version | Classical break of Curve25519 | Quantum computer | Replacement | Issue |
|---|---|---|---|---|---|---|---|
| 1 | 1:1 sessions: `sessions.rs`, `public_keys.rs`, ADR-0016 | X25519 and ML-KEM-1024 (Kyber1024 in the code) in the first message, SPQR next to the double ratchet. Identity keys are Curve25519 | libsignal v0.110.0 (pinned commit), libcrux-ml-kem 0.0.13, spqr 1.7.1 | Content stays secret, because ML-KEM must break too. Invites carry post-quantum signatures of both sides, so a forged key in an invite is noticed (T70) | The same, as long as ML-KEM holds | Keep the hybrid. Post-quantum identity keys when Signal's library has them | [#203](https://github.com/datadir-lab/alkanet/issues/203) for identities |
| 2 | Account and main-device signatures: `signatures.rs`, ADR-0024 | XEdDSA and ML-DSA-65; both must be valid | libsignal v0.110.0, libcrux-ml-dsa 0.0.13 | Safe while ML-DSA holds | Safe while ML-DSA holds | None needed | - |
| 3 | A device joins an account: `src/identity/core/src/device.rs`, ADR-0024 | Two signatures: the device's own key (XEdDSA and ML-DSA-65) and its session identity key (XEdDSA only) | libsignal v0.110.0 | The device list cannot be forged, because the device's own key is hybrid. But whoever finds a session identity key can stand in for that device when sessions start | The same | Bind session identities to the hybrid key wherever a session starts | [#203](https://github.com/datadir-lab/alkanet/issues/203) |
| 4 | Hiding who writes: `wrapping.rs` | HPKE `Base_X25519_HkdfSha256_Aes256Gcm` to the reader's identity key, no forward secrecy | libsignal's `signal-crypto` on hpke-rs 0.8.3 | Relays, and whoever recorded them, learn who wrote to whom. The content stays secret (row 1) | The same | Hybrid wrapping with ML-KEM | [#110](https://github.com/datadir-lab/alkanet/issues/110) (T72) |
| 5 | Requests to relays: `requests.rs`, ADR-0027 | HPKE `Base_X25519_HkdfSha256_Aes256Gcm` to the relay's key, answer with AES-256-GCM | `signal-crypto` on hpke-rs 0.8.3 | Recorded requests show addresses and secrets of mailboxes, so mailboxes that still exist can be emptied or taken over. A relay can be impersonated | The same | Hybrid HPKE (X-Wing or an ML-KEM suite). A wire-format change that needs an ADR | [#202](https://github.com/datadir-lab/alkanet/issues/202) (T181, T182) |
| 6 | Saved data: `src/crypto/adapters/vault`, ADR-0021 | AES-256-GCM-SIV, Argon2id | aes-gcm-siv 0.12.1, argon2 0.6.0 | Not affected | Grover halves the security of a 256-bit key, which still leaves enough **[Inference]** | None needed | - |
| 7 | Pins of the Tor program: `src/routes/adapters/tor/src/pins.rs`, `plugins/tor/tor.sha256`, ADR-0029 | SHA-256. The signed list of the Tor Project is checked with OpenPGP (`plugins/tor/key.asc`) | `sha2` | Not affected. The signing key of the list is RSA-4096 (`key.asc`), not an elliptic curve | RSA falls too, so a false signed list could pass. The pins of the version in use still hold | Follow the Tor Project's signing keys | - |
| 8 | The Tor program: `plugins/tor/plugin.toml`, ADR-0026, ADR-0029 | ntor (X25519) for circuits, Ed25519 for relay identities and v3 onion addresses, TLS between relays | Tor 0.4.9.18 with OpenSSL 3.5.10, from the Tor Browser 16.0.4 expert bundle | Recorded circuits can show which relays we use. Onion addresses can be impersonated. Row 5 does not help, because it rests on the same curve | The same. TLS between relays protects only links where both ends offer ML-KEM | Tor's own post-quantum handshakes, see below | [#205](https://github.com/datadir-lab/alkanet/issues/205) (T182) |
| 9 | Fast route: `src/routes/adapters/direct`, a plain TCP connection | Only the HPKE of row 5. No TLS | - | As row 5, and the whole network on the way can record | As row 5 | As row 5 | [#202](https://github.com/datadir-lab/alkanet/issues/202) |
| 10 | Planned radio groups: section 3 of the spec | A 64-byte signature by default, the size of an Ed25519-class signature. Not built yet | - | Radio messages could be forged | The same | Group tags, changing keys, or a signature sent once over another link | [#204](https://github.com/datadir-lab/alkanet/issues/204) |

Corrections against the issue's draft table, found in the code:

- Row 3: a join does not rest on the session identity key alone. The device's own key signs too, with both
  methods (`Device::join`, `Device::agreed`). What remains weak is the session identity itself.
- Row 4 and row 5 use the same HPKE suite from libsignal's `signal-crypto`, which uses hpke-rs.
  `curve25519-dalek` 5.1.0 and `x25519-dalek` 3.0.0 come in only through `libsignal-core`. We use neither directly.

## Tor

1. **Links.** Relays talk TLS to each other. The pinned bundle carries OpenSSL 3.5.10 (1 Dec 2026). We read this
   from the version text in `libssl.so.3` and `libcrypto.so.3` of the Linux x86_64 archive, whose hash matches
   `plugins/tor/tor.sha256`, without running it. Both libraries and the `tor` program contain the name of the
   hybrid group `X25519MLKEM768`.
2. **ML-KEM in TLS.** OpenSSL 3.5 offers `X25519MLKEM768` by default
   ([notes](https://openssl-library.org/news/openssl-3.5-notes/)). Tor 0.4.8.17 and later offer it with OpenSSL
   3.5 or later. On 27 Feb 2026, 32.32% of relays supported it
   ([tor-relays](https://archives.seul.org/or/relays/Feb-2026/msg00063.html)). Later counts of 34.65% (1 Mar) and
   44.57% (18 Jun) were seen only in search excerpts **[Unverified]**. A link is protected only if both ends
   offer it, and this protects the link, not the circuit.
3. **Circuits.** Circuits are built with ntor or ntor v3, both X25519. No post-quantum circuit handshake has been
   released, in C Tor or Arti. CGO, stable in Arti 2.5.0, changes relay encryption, not the handshake
   ([Arti 2.5.0](https://blog.torproject.org/arti_2_5_0_released/)).
4. **Relay identities and onion addresses.** Ed25519. A v3 onion address is an Ed25519 public key. No
   post-quantum replacement has been published.
5. **Proposals.** [Proposal 269](https://spec.torproject.org/proposals/269-hybrid-handshake.html) (hybrid
   handshakes, 2016) has the state Needs-Revision.
   [Proposal 355](https://spec.torproject.org/proposals/355-revisiting-pq.html) (2025) is Informational: it
   compares post-quantum handshakes and builds nothing.
6. **What this means for us [Inference].** Private mode hides our IP address with a network whose circuits and
   onion addresses rest on Curve25519. We cannot change that ourselves, and we do not promise a date.
   [#205](https://github.com/datadir-lab/alkanet/issues/205) follows the Tor Project. Nothing is reported to it
   from this project (security rule 6).

## Dependencies that would have to change

| Dependency | Version here | What it has published about post-quantum cryptography |
|---|---|---|
| libsignal (`libsignal-protocol`, `signal-crypto`) | v0.110.0, pinned commit | PQXDH ([spec](https://signal.org/docs/specifications/pqxdh/)) and SPQR in the Triple Ratchet ([blog](https://signal.org/blog/spqr/), 2 Oct 2025). v0.110.0 added post-quantum device linking ([release](https://github.com/signalapp/libsignal/releases/tag/v0.110.0)). Identity keys stay Curve25519. Its HPKE uses only the X25519 suite. No statement on the announcement |
| hpke-rs | 0.8.3 | Offers X-Wing (draft 06) next to the classical KEMs, no plain ML-KEM ([docs.rs](https://docs.rs/crate/hpke-rs/latest)). The IETF works on post-quantum HPKE ([draft-ietf-hpke-pq-05](https://www.ietf.org/archive/id/draft-ietf-hpke-pq-05.txt)) and X-Wing ([draft](https://datatracker.ietf.org/doc/draft-connolly-cfrg-xwing-kem/)), neither an RFC yet |
| curve25519-dalek | 5.1.0, through `libsignal-core` | Nothing found |
| x25519-dalek | 3.0.0, through `libsignal-core` | Nothing found |
| Tor | 0.4.9.18 | Hybrid TLS with OpenSSL 3.5; proposals 269 and 355; no post-quantum circuits or onion services (see above) |
| OpenSSL | 3.5.10, inside the Tor bundle | ML-KEM, ML-DSA and SLH-DSA; hybrid TLS groups by default since 3.5.0 ([notes](https://openssl-library.org/news/openssl-3.5-notes/)) |

## Consequences **[Inference, medium confidence]**

- Chats and accounts need no change now: both already need a lattice scheme to break as well.
- The weakest places are metadata and access: who writes to whom (row 4), mailbox secrets in requests (rows 5
  and 9), and which relays we use (row 8). Recordings made today could reveal them later.
- Requests to relays matter most, because they carry secrets that still work later. #202 is the first to do.
- Radio signatures (row 10) should be decided before the radio format is fixed.

## Watch list

Check on or before **2027-01-31**, and update this file:

- The [joint statement](https://www.anthropic.com/news/joint-statement-cryptography) and any paper that follows it
- NSA and CISA press releases on post-quantum cryptography ([nsa.gov press room](https://www.nsa.gov/Press-Room/))
- [ePrint](https://eprint.iacr.org/) for elliptic-curve discrete logarithms, and [CIRG](https://cirg.org/)
- [Valsorda](https://words.filippo.io/), [PostQuantum](https://postquantum.com/), [Café Security](https://research.cafesecurity.com/pqc/december-2026)
- [libsignal releases](https://github.com/signalapp/libsignal/releases) and the [Signal blog](https://signal.org/blog/)
- [hpke-rs](https://docs.rs/crate/hpke-rs/latest) and the IETF HPKE and X-Wing drafts
- [Tor blog](https://blog.torproject.org/), [Tor proposals](https://spec.torproject.org/proposals/), the tor-relays list
- [OpenSSL news](https://openssl-library.org/news/)
- [Matrix blog](https://matrix.org/blog/)

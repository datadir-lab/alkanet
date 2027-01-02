# 01. End-to-end encryption: which design to choose

Status: research input for an ADR. Researched 2026-12-25. Scope: Rust core, native desktop, macOS, Android, no browser. The network has no single trusted server, and messages can be late, reordered or split by a partition.

**How to read this.** Statements with a link were read at the source, unless tagged. Tags:

- **[Inference]** my reasoning, not a sourced fact.
- **[Secondary]** read in reporting about a source, not in the source itself.
- **[Unverified]** could not be confirmed.

Confidence (high, medium, low) is given for conclusions, not for each fact.

---

## Key findings

1. **Do not ship anything that rests on X25519 or Ed25519 alone.** This is new as of this month.
   - On 5 December 2026 Anthropic and OpenAI jointly said they had each found mathematical weaknesses in "some of the cryptography that protects the internet", not affecting NIST's post-quantum standards and not an immediate threat. They did not name the algorithm ([joint statement](https://www.anthropic.com/news/joint-statement-cryptography)).
   - Filippo Valsorda reads the NSA advisory of 2 December as meaning 256-bit curves are "likely broken or significantly weaker than we thought" ([post](https://words.filippo.io/nsa-advisory/)). **No lab or agency has confirmed that.**
   - The practical result does not depend on who is right: hybrid post-quantum (PQ) confidentiality is mandatory from version 1, and PQ *authentication* moves from "later" to "design it in now".
2. **1:1 chats: the best-analysed design is Signal's Triple Ratchet** (Double Ratchet plus a sparse ML-KEM ratchet), started by a PQXDH-style handshake. Signal's own version still authenticates with classical keys only ([PQXDH spec](https://signal.org/docs/specifications/pqxdh/)), so we would add an ML-DSA identity key. That addition needs outside review.
3. **Groups are the real problem.** Standard MLS needs all members to agree on one order of commits ([RFC 9750 §5.2](https://www.rfc-editor.org/rfc/rfc9750.html)). Every decentralised fix I found is an expired draft, a research prototype or an unaudited library.
4. **Recommendation for groups:** start with *sender keys distributed over the PQ pairwise channels*, plus a signed membership graph. It has no shared epoch, so a partition cannot fork the keys. Keep it behind an interface and add MLS later for large groups that accept an ordering node.
5. **LoRa-class links cannot carry PQ handshakes or PQ signatures in normal use.** An ML-DSA-44 signature alone is 2,420 bytes. Agree keys elsewhere (QR code, Wi-Fi, internet), then use symmetric epochs with about 25 bytes of overhead per packet.
6. **Licence decides the implementation.** Signal's code is AGPL-3.0 and "unsupported" outside Signal ([README](https://github.com/signalapp/libsignal)). I found no audited, permissively licensed Rust implementation of a PQ double ratchet.
7. **Most real breaks were not broken ciphers.** They were in identity binding, device verification, group membership and state handling. Four critical Matrix SDK advisories on 17 December 2026 are all of that kind ([one of them](https://github.com/matrix-org/matrix-rust-sdk/security/advisories/GHSA-847h-2gmw-xp5h)).

---

## 1. The elliptic-curve news, and what it changes

Where it would hit our code, Tor and our dependencies, updated: [15-curve-exposure.md](15-curve-exposure.md).

### What is established

| Date (2026) | Event | Source |
|---|---|---|
| 28 Oct | An academic paper gives a classical algorithm for elliptic-curve discrete logs over prime fields that beats Pollard's rho *asymptotically* | [ePrint 2026/3187](https://eprint.iacr.org/2026/3187) |
| 30 Nov | Anthropic publishes a quantum attack on some module lattices, the family behind ML-KEM and ML-DSA. Independent cryptographers say it "falls far short of compromising the current NIST standards" and recommend continuing the PQ move, using hybrids and the highest level each application can support | [CIRG statement](https://cirg.org/statements/1/) |
| 2 Dec | NSA tells national-security system owners to accelerate PQ migration "immediately". Its inventory list flags elliptic curves other than P-384 and P-521, and EdDSA | Quoted in [Valsorda](https://words.filippo.io/nsa-advisory/); the NSA page refused automated access |
| 5 Dec | Joint statement by the two labs (above) | [Statement](https://www.anthropic.com/news/joint-statement-cryptography) |
| Mid Dec | Two preprints cut the asymptotic cost to L[1/2]. The authors say large hidden constants keep it impractical for P-256 | [2612.02490](https://hexagonmath.org/2612.02490v1), [2612.03048](https://hexagonmath.org/2612.03048v1) |
| 24 Dec | Matrix says its crypto team has moved to PQXDH "as a priority given the developments" | [Matrix](https://matrix.org/blog/2026/12/24/metadata-private-matrix/) |

### What is not established

- Which algorithm the labs broke, at what cost, and whether Curve25519 is affected. The New York Times reported elliptic curves, with one source saying only a weaker form is affected **[Secondary]** ([summary, updated 23 Dec](https://postquantum.com/security-pqc/256-bit-elliptic-curves-broken/)).
- The mid-December preprints are not settled results. The first states that it is primarily AI-generated and that no part had been both checked and understood by a human ([provenance statement](https://hexagonmath.org/2612.02490v1)).
- A competing reading is that the NSA was only restating old policy, since P-256 and EdDSA were never approved for those systems ([CSA note](https://labs.cloudsecurityalliance.org/research/csa-research-note-nsa-immediate-pqc-directive-private-disclo/)).

### Consequences for us **[Inference, high confidence]**

- **Recorded traffic is at risk.** Anything sent today under X25519 alone may be readable later.
- **Lattices are not beyond doubt either.** Keep the hybrid, so an attacker must break two different kinds of maths.
- **A pre-shared secret is the only layer that survives both failing.** When two people meet, a QR scan can carry a 256-bit secret that is mixed into the key schedule. It costs nothing on the wire. Matrix's lead describes the same fallback for a world where public-key crypto collapses, at the cost of forward secrecy ([Matrix](https://matrix.org/blog/2026/12/24/metadata-private-matrix/)). As an *extra* input rather than a replacement, we keep forward secrecy too.
- **Algorithms must be replaceable** by protocol version, with downgrade protection, without changing the message format.

---

## 2. One-to-one chats

Two terms used throughout. *Forward secrecy* (FS): stealing today's keys does not reveal past messages. *Post-compromise security* (PCS): after a theft, the conversation heals once new keys are mixed in.

| Option | FS / PCS | Post-quantum | Fits late or reordered delivery | Evidence | Drawback for us |
|---|---|---|---|---|---|
| X3DH + Double Ratchet | Yes / yes | No | Yes, skipped keys are kept up to a limit | Most studied | No longer acceptable alone |
| **PQXDH + Triple Ratchet** | Yes / yes | Hybrid confidentiality in handshake *and* ratchet; classical authentication | Yes | Reductionist proof of PQXDH ([2024/702](https://eprint.iacr.org/2024/702)); Triple Ratchet at Eurocrypt 2025 ([2025/078](https://eprint.iacr.org/2025/078)); ProVerif models and verified Rust ([SPQR](https://github.com/signalapp/SparsePostQuantumRatchet)); deployed | AGPL code |
| SimpleX PQ ratchet (X448 + sntrup761) | Yes / yes | Hybrid | Yes | Trail of Bits 2026 | Padded header is 2,310 bytes ([spec](https://github.com/simplex-chat/simplexmq/blob/stable/protocol/pqdr.md)); Haskell; AGPL |
| Olm (vodozemac) | Yes / yes | No, PQXDH is an [open issue](https://github.com/matrix-org/vodozemac/issues/120) since Jan 2024 | Yes, with a 40-key skip buffer **[Secondary]** | One audit | Classical only today |
| Noise (snow) | FS per session / no healing within a session | Not in core; PQNoise is separate research | No, it is a channel protocol | Trail of Bits 2024 | Right for *transport* links between nodes, wrong for stored messages |
| MLS with two members | Yes / yes | Through PQ suites | Weak | RFC 9420 | The [two-party profile](https://datatracker.ietf.org/doc/draft-kohbrok-mls-two-party-profile/) assumes both parties online and ordered delivery; async is a TODO |

### How the sparse PQ ratchet works, in numbers

- An ML-KEM-768 exchange is split into erasure-coded chunks sent alongside ordinary messages. Any sufficient subset of chunks rebuilds it, so loss and reordering are tolerated ([Signal blog](https://signal.org/blog/spqr/)).
- With 32-byte chunks the [ML-KEM Braid spec](https://signal.org/docs/specifications/mlkembraid/) lists 3 + 30 + 36 + 5 = 74 chunks for one PQ epoch. Its authentication costs 64 bytes per epoch.
- Healing therefore needs traffic in **both directions**. If the peer never replies, the set of exposed messages is unbounded (same spec, §3.1).
- Choosing a small field makes stalling easier: with GF(2^8), blocking 86% of messages stops progress; with GF(2^16) it takes over 99.9% (§3.5).
- Downgrade is only allowed on the first exchange ([Signal blog](https://signal.org/blog/spqr/)). Commits in September and November 2026 still tightened this ("Disallow unsupported versions from turning off PQ ratcheting") ([history](https://github.com/signalapp/SparsePostQuantumRatchet/commits/main)). Negotiation code is a place where bugs hide.

### Lessons from SimpleX's 2026 audit

Trail of Bits reported 75 issues, 6 of them high. Two medium findings bear directly on our handshake and remain unresolved: the hybrid handshake does not bind the KEM public key or ciphertext, and the user-facing security code does not cover the PQ parameters ([findings page](https://github.com/simplex-chat/simplex-chat/blob/master/blog/20261123-trail-of-bits-security-audit-2026-findings.md), marked draft). **Bind everything in the transcript, and derive the safety number from both the classical and PQ keys.**

### What experts favour

- CIRG: hybrids based on different mathematics, highest practical level, agile design ([statement](https://cirg.org/statements/1/)).
- Valsorda: hybrid for key exchange, but for *signatures* he now argues for plain ML-DSA-44 because hybrid authentication "makes no sense to me anymore" **[Secondary]** ([post](https://words.filippo.io/crqc-timeline)). This conflicts with CIRG's general advice. I side with hybrid signatures for the identity key only: the added cost of Ed25519 is 96 bytes next to several kilobytes. Confidence: medium.
- SimpleX chose sntrup761 over ML-KEM, citing its longer use in OpenSSH and concerns about the NIST process ([spec](https://github.com/simplex-chat/simplexmq/blob/stable/protocol/pqdr.md)). ML-KEM is where verified Rust code and other messengers are.

---

## 3. Group chats

### Why MLS alone is not enough

RFC 9750 describes two kinds of delivery service. The strongly consistent kind orders commits. The eventually consistent kind lets clients break ties themselves, which means either pausing or keeping old group states for a while. Keeping old states weakens forward secrecy, so they must be deleted "within a reasonable amount of time" ([§5.2](https://www.rfc-editor.org/rfc/rfc9750.html)). A LoRa mesh or a national shutdown can last longer than any reasonable time. **[Inference]**

This has already gone wrong in practice. The audit of White Noise (MLS over Nostr relays) found "No Deterministic Commit Race Resolution", rated high: a malicious admin sends two commits to different relays and the group splits permanently. It was fixed with a deterministic winner ([Least Authority, Mar 2026](https://leastauthority.com/wp-content/uploads/2026/03/Least-Authority-White-Noise-MDK-Final-Audit-Report.pdf), Issue K).

### Candidates

| Design | Survives partition? | Cost of a key update | FS / PCS | PQ today | Status, Dec 2026 |
|---|---|---|---|---|---|
| Pairwise fan-out | Yes | n ciphertexts per *message* | As 1:1 | Inherits | Simple; fine for about 10 devices |
| **Sender keys** (Signal, WhatsApp) | Yes, each sender's chain is independent | n small pairwise messages per sender | FS yes; PCS only when keys are rotated | Inherits from pairwise | Widely deployed. Formal analysis proves only a "weak" notion and proposes fixes ([2023/1385](https://eprint.iacr.org/2023/1385)) |
| Megolm (Matrix) | Yes | As above | Partial FS, no built-in PCS, no transcript consistency ([own spec](https://gitlab.matrix.org/matrix-org/olm/-/blob/master/docs/megolm.md)) | No | Widely deployed, audited code |
| MLS, RFC 9420 | **No**, needs an agreed order | log n, up to n | Strong | Suites in final IETF stage | Deployed, e.g. [encrypted RCS from May 2026](https://www.apple.com/newsroom/2026/05/end-to-end-encrypted-rcs-messaging-begins-rolling-out-today-in-beta/) |
| DeMLS / DMLS, from FREEK ([2023/394](https://eprint.iacr.org/2023/394)) | Forks tolerated, then resolved | As MLS, about 10 kB stored per commit, 32-byte epoch ID per message | FS improved for one secret only; other old keys still weaken it | Could use PQ suites | [Draft-03 expired](https://datatracker.ietf.org/doc/draft-kohbrok-mls-dmls/) Apr 2026. Authors advise against long-lived forks |
| DiMLS, one MLS group per sender | Yes, no global order needed | Linear | Good; offline members must eventually be dropped | Could use PQ suites | [Draft-02 expired](https://datatracker.ietf.org/doc/draft-xue-distributed-mls/) Apr 2026; adding members back is out of scope |
| DCGKA, Weidner et al. ([2020/1281](https://eprint.iacr.org/2020/1281)) | Yes | Linear: about 40 kB per update at 128 members (classical) | Both, proven | No | Prototype by the authors; basis of p2panda |
| p2panda-encryption 0.8.3 | Yes | Linear | Both, in "message" mode | **No**, says so itself | "Not yet received a security audit"; not recommended for high-risk use ([README](https://github.com/p2panda/p2panda/tree/main/p2panda-encryption)) |
| BeeKEM / Keyhive ([2026/1434](https://eprint.iacr.org/2026/1434)) | Yes | log n common case, n worst | PCS yes, **no FS by design** | No, X25519 | Unaudited, "do not use in production". Known gap: a revoked member can re-seat a key ([threat model](https://github.com/inkandswitch/keyhive/blob/main/design/threat_model.md)) |
| Causal TreeKEM | Partly | log n | PCS only | Needs special primitives | Superseded research ([comparison table](https://www.cl.cam.ac.uk/~arb33/papers/WeidnerEtAl-DecentralisedGroupKeyAgreement-CCS2021.pdf)) |
| DeCAF ([2022/559](https://eprint.iacr.org/2022/559)) | Designed for append-only logs | Sublinear | Yes | No | Paper only, no implementation found |

The June 2026 informational draft by the authors of both variants gives the clearest advice: DeMLS for federated servers, DiMLS for meshes where topology changes a lot ([draft-xue-mls-decentralized](https://datatracker.ietf.org/doc/draft-xue-mls-decentralized/)). Sender keys have the same shape as DiMLS: each sender controls their own chain. **[Inference]**

### Matrix's work, as of 24 December 2026

- Matrix's lead published experimental layers with MLS plus an ordering "arbiter", and with DMLS using X-Wing, one leaf per user and fork healing, checked with partition-injecting chaos tests and formal models. He calls it "pretty much science fiction" and warns against any production use ([post, 24 Dec 2026](https://matrix.org/blog/2026/12/24/metadata-private-matrix/)).
- The spec core team does not support tying Matrix to centralised MLS (MSC4256). Reasons given: lost decentralisation, lost agility, and no option for low-bandwidth links (same post).
- Joining a 1,000-device room with X-Wing cost about 55 MB of total server traffic (same post).
- The upstream DMLS branch of OpenMLS was last touched in June 2025 ([branch](https://github.com/phnx-im/openmls/tree/konrad/dmls_basics)). Matrix used a fork of it.

### What no design gives you for free

- **Membership under partition.** If Alice removes Bob while Bob adds Carol, cryptography cannot say who is right. It needs a rule. p2panda uses "strong removal": a removed member's concurrent additions do not count, and two members who remove each other both leave ([design](https://p2panda.org/2025/02/24/group-encryption.html)). **I recommend the same rule**: it errs towards secrecy.
- **Everyone seeing the same chat.** A 2026 study shows today's major messengers let a malicious member show different content to different people without warning ([USENIX Security '26](https://www.usenix.org/node/320826)). Hash-linking messages to their predecessors makes this detectable.
- **Replay and reordering by insiders.** Practical against MLS and Session group encryption unless the application adds checks ([2025/554](https://eprint.iacr.org/2025/554)).

---

## 4. Post-quantum sizes and small packets

### Standards status

- ML-KEM, ML-DSA and SLH-DSA are final standards. FN-DSA (Falcon) is not: in September 2026 NIST was still revising the plan for the *draft* ([pqc-forum](https://groups.google.com/a/list.nist.gov/g/pqc-forum/c/7z-y5qp-W2Y/m/a11CmUsuBQAJ)).
- **MLS PQ suites:** draft-09 (23 Dec 2026) defines eleven suites and is before the IESG, with a decision meeting on 7 January 2027 ([status](https://datatracker.ietf.org/doc/draft-ietf-mls-pq-ciphersuites/)). Only 0x0020 combines a hybrid KEM with ML-DSA; the other hybrid-KEM suites keep classical signatures. No suite has hybrid signatures.
- **X-Wing** (ML-KEM-768 + X25519) is still a [draft](https://datatracker.ietf.org/doc/draft-connolly-cfrg-xwing-kem/).
- **Amortised PQ for MLS** (a slow PQ group feeding a fast classical one) is [expired](https://datatracker.ietf.org/doc/draft-ietf-mls-combiner/) but queued by the chairs. [SlimMLS](https://datatracker.ietf.org/doc/draft-robert-mls-slim/), which replaces large objects by hashes, is an individual draft.

### Does it fit?

Packets needed for the raw object. Meshtastic's maximum data payload is 233 bytes ([protobuf](https://github.com/meshtastic/protobufs/blob/master/meshtastic/mesh.proto)); I assume 200 usable bytes for a good link and 40 for a poor one.

| Object | Bytes | At 200 B | At 40 B | Verdict |
|---|---:|---:|---:|---|
| X25519 key | 32 | 1 | 1 | Fits, not sufficient alone |
| Ed25519 signature | 64 | 1 | 2 | Fits, not sufficient alone |
| ML-KEM-512 key / ciphertext | 800 / 768 | 4 / 4 | 20 / 20 | Emergency only |
| ML-KEM-768 key / ciphertext | 1,184 / 1,088 | 6 / 6 | 30 / 28 | Rare, erasure-coded |
| X-Wing key / ciphertext | 1,216 / 1,120 | 7 / 6 | 31 / 28 | Rare, erasure-coded |
| FN-DSA-512 signature | 666 | 4 | 17 | Not standardised yet |
| ML-DSA-44 signature | 2,420 | 13 | 61 | No |
| ML-DSA-65 signature | 3,309 | 17 | 83 | No |
| SLH-DSA-128s signature | 7,856 | 40 | 197 | No |

Sizes: [FIPS 203](https://nvlpubs.nist.gov/nistpubs/FIPS/NIST.FIPS.203.pdf), [FIPS 204](https://nvlpubs.nist.gov/nistpubs/FIPS/NIST.FIPS.204.pdf), [FIPS 205](https://nvlpubs.nist.gov/nistpubs/FIPS/NIST.FIPS.205.pdf), [X-Wing](https://datatracker.ietf.org/doc/draft-connolly-cfrg-xwing-kem/), [Falcon](https://falcon-sign.info/). Packet counts are my arithmetic, before headers and retransmission.

For scale: one ML-KEM-768 key takes 24 LoRaWAN frames at the slowest European rate, about 1.8 hours under the 1% duty cycle **[Secondary]** ([arXiv 2611.12479](https://arxiv.org/pdf/2611.12479)).

Isogeny-based key exchange (CTIDH) is the tempting small alternative. Matrix's mixnet test found it made each message take roughly 30 seconds, mostly CPU, against 3 to 4 with X25519 ([Matrix](https://matrix.org/blog/2026/12/24/metadata-private-matrix/)). Its quantum security at small parameters is disputed **[Secondary]** ([2023/793](https://eprint.iacr.org/2023/793)). Not recommended.

### Proposed low-bandwidth mode **[Inference; needs cryptographer review]**

1. **Agree on a fast link, talk on a slow one.** While on Wi-Fi, internet or in person, the PQ ratchet derives a separate "radio" root secret for each pair or group.
2. **Symmetric epochs.** From that root derive one one-way chain per sender and per epoch. Each message key is used once and deleted, which gives forward secrecy but no healing until the next fast link.
3. **Compact frame:** 1 byte version and type, 8 bytes rotating tag, 16 bytes authentication tag, so **25 bytes**. That leaves 208 of 233 bytes, or 25 of 50. The tag is a keyed function of the counter, so it identifies the key without exposing sender, group or counter.
4. **Trickle healing.** Spare airtime may carry erasure-coded KEM chunks, as in the Braid. At 32 bytes per chunk this is about 74 chunks per epoch, spread over both directions: days, not minutes.
5. **Say so in the UI.** A chat on radio-only keys is weaker, and clients should show it.
6. **Group authorship is an open problem.** With shared symmetric keys any member can forge another's message; per-message PQ signatures do not fit. Candidate: a short MAC per recipient in tiny groups, or one ML-DSA signature over a batch once a fast link returns.

---

## 5. Privacy and identity features

### Deniability
- PQXDH is weaker here than X3DH because of its signed prekey ([2024/741](https://eprint.iacr.org/2024/741)) **[Secondary]**. A later analysis maps when it is and is not deniable against a future quantum judge, and proposes ring signatures for a fully PQ version ([2025/1090](https://eprint.iacr.org/2025/1090)). I found no deployment of that.
- **Do:** never sign message content with the long-term identity. Sign prekeys and device lists only. For groups, sign with a throwaway key per sender and epoch, delivered over the pairwise channel. **[Inference]**
- Do not promise deniability to users. A PQ-signed prekey still shows the account existed and was active.

### Sender hiding
- Signal's sealed sender has been attacked twice. Delivery receipts allow statistical linking in as few as 5 messages ([NDSS 2021](https://www.ndss-symposium.org/ndss-paper/improving-signals-sealed-sender/)) **[Secondary]**. In 2026, missing checks in the Android version let a malicious server inject messages undetectably; the flaw had probably existed since 2018 and was patched in eight days ([2026/484](https://eprint.iacr.org/2026/484)).
- **Do:** give each contact and group its own unlinkable mailbox address with no sender field, as SimpleX does with queues, instead of an identity-based address plus a hiding layer. Make receipts optional, delayed and batched. **[Inference]**

### Header encryption and padding
- Encrypt ratchet headers. The [Double Ratchet spec](https://signal.org/docs/specifications/doubleratchet/) has a header-encryption variant.
- Pad to a few fixed sizes per transport. For large files use PADMÉ-style rounding. Keyhive notes that deterministic padding does not stop compression attacks, so **never compress secrets together with content from others** ([threat model](https://github.com/inkandswitch/keyhive/blob/main/design/threat_model.md)).

### Verifying people without a central authority
1. **Out of band:** QR code or safety number over *all* identity keys, classical and PQ. QR scans also exchange the pre-shared secret from section 1.
2. **Trust on first use** with a loud, blocking warning on change for verified contacts.
3. **Self-owned device log:** each user keeps an append-only, signed list of devices. Contacts replicate it and compare heads inside encrypted messages. This is key transparency without an operator. **[Inference]** The nearest published design, MINGLE, does in-band gossip for *server-run* logs and adds 119 bytes to each message that carries it ([2026/1010](https://eprint.iacr.org/2026/1010)).
4. **Optional:** ask mutual contacts to confirm a key ([DKVE](https://arxiv.org/abs/2606.26486)), and external logs for communities that run servers. The IETF architecture for these is in the RFC Editor queue ([keytrans](https://datatracker.ietf.org/doc/draft-ietf-keytrans-architecture/)).

### Multiple devices and compromise
- Each device has its own keys. The user identity key only signs the device list.
- Showing contacts every device leaks information. MLS [virtual clients](https://datatracker.ietf.org/doc/draft-ietf-mls-virtual-clients/) and Matrix's per-user leaf both hide this. Postpone it, but do not put device counts in cleartext metadata.
- Removing a device must rotate every key it held. Members who are partitioned will keep encrypting to it until they hear. Show "not everyone has seen this removal yet".

### Backup and recovery
- Signal's model is a good base: a random 64-character recovery key made on the device, never sent to the server, with no recovery if lost ([Signal](https://signal.org/blog/introducing-secure-backups/)).
- A 2026 preprint criticises a single static key because one leak opens the whole history **[Secondary]** ([2026/1513](https://eprint.iacr.org/2026/1513)). Rotate backup keys per period.
- **Never back up live ratchet state.** Restoring it twice reuses keys. Back up history and identity, then start new sessions. **[Inference, high confidence]**
- Optional: split the recovery key among trusted contacts with Shamir sharing.

### Attachments
- One random 256-bit key per file, chunked authenticated encryption so parts can be verified and resumed, padded size. Send key, hash and length inside the encrypted message. This is symmetric, so it is unaffected by the curve news and works over any bridge.
- Do not derive the key from file content: it reveals who has the same file.
- The [MLS attachments draft](https://datatracker.ietf.org/doc/draft-sullivan-mls-attachments/) (July 2026) covers random access to large files and is worth copying from.
- Do not send attachments over LoRa. Send the reference and fetch later.

---

## 6. Rust implementations

Versions and dates are from [crates.io](https://crates.io/) and GitHub on 2026-12-25. All repositories listed had commits in December 2026, except clatter, whose activity I did not check.

| Library | Version | Licence | Audit | Known issues in 2026 | Use |
|---|---|---|---|---|---|
| [libsignal](https://github.com/signalapp/libsignal) | 0.110.0, 18 Dec | **AGPL-3.0** | No dedicated public audit found; protocol heavily studied | Two injection attacks patched ([2026/484](https://eprint.iacr.org/2026/484)) | Best 1:1 code, if AGPL is acceptable. Unsupported outside Signal, APIs change without notice, not on crates.io |
| [SPQR](https://github.com/signalapp/SparsePostQuantumRatchet) | 1.7.0, 12 Nov (1.7.1 being prepared) | **AGPL-3.0** | No audit found; machine-verified panic-free, ProVerif models | Stricter downgrade rules added | PQ ratchet as a separate component |
| [vodozemac](https://github.com/matrix-org/vodozemac) | 0.12.0, 2 Dec | Apache-2.0 | Least Authority, no significant findings | Panic on malformed keys; weak key erasure ([advisories](https://github.com/matrix-org/vodozemac/security/advisories)). It also accepted all-zero DH outputs: Soatok called this serious, Matrix [disputes impact](https://matrix.org/blog/2026/02/analysis-of-reported-issues-in-vodozemac/) but agreed to add the check | Best permissive ratchet; classical only |
| [OpenMLS](https://github.com/openmls/openmls) | 0.10.0, 22 Dec | MIT | [SRLabs, Mar 2026](https://blog.openmls.tech/SRL-OpenMLS_security_assurance_assessment.pdf): 8 issues, 1 high (truncated MACs accepted) | Six advisories in 2026, two high ([list](https://github.com/openmls/openmls/security/advisories)) | First choice for MLS. PQ suites exist behind a feature flag |
| [mls-rs](https://github.com/awslabs/mls-rs) | 0.58.2, 19 Dec | Apache-2.0 or MIT | States it has **no** full third-party audit | None published | Alternative MLS; PQ behind a feature in the AWS-LC backend |
| [RustCrypto ml-kem](https://github.com/RustCrypto/KEMs), [ml-dsa](https://github.com/RustCrypto/signatures), x-wing | 0.3.8, 0.1.3, 0.1.1 | Apache-2.0 or MIT | "Never been independently audited" (each README) | ml-dsa: timing leak and two verification bugs in Jan 2026 | Pure Rust, easy builds; not as the only implementation |
| RustCrypto chacha20poly1305 | 0.11.0 | Apache-2.0 or MIT | NCC Group, no significant findings | None in RustSec | Default AEAD |
| [curve25519-dalek](https://github.com/dalek-cryptography/curve25519-dalek) family | 5.1.0; x25519 and ed25519 at 3.0.0 | BSD-3-Clause | Not checked **[Unverified]** | Wrong results on AVX-512, fixed in 5.1.0 ([RUSTSEC-2026-0620](https://rustsec.org/advisories/RUSTSEC-2026-0620.html)) | Classical half of hybrids |
| [aws-lc-rs](https://github.com/aws/aws-lc-rs) | 1.20.0, 12 Dec | ISC and (Apache-2.0 or ISC) | FIPS validation track | Several AWS-LC advisories, mostly certificate parsing we would not use | Strong candidate for ML-KEM and AEAD. C code, but default builds need neither CMake nor bindgen |
| [libcrux](https://github.com/celabshq/libcrux) | ml-kem 0.0.13, 9 Dec | Apache-2.0 | Formally verified core, still "pre-release" | About a dozen RustSec entries, including wrong results on aarch64 in *unverified* glue ([RUSTSEC-2025-0133](https://rustsec.org/advisories/RUSTSEC-2025-0133.html)) and a verification bug in ML-DSA ([RUSTSEC-2026-0125](https://rustsec.org/advisories/RUSTSEC-2026-0125.html)) | ML-KEM used by Signal's SPQR. Pin exact versions |
| [snow](https://github.com/mcginty/snow) | 0.10.3, 1 Dec | Apache-2.0 or MIT | Trail of Bits 2024, minor issues | Nonce reuse when a failed write is retried ([GHSA-hxgq-9wwm-g797](https://github.com/mcginty/snow/security/advisories/GHSA-hxgq-9wwm-g797)) | Transport links only |
| [clatter](https://github.com/jmlepisto/clatter) (PQ Noise) | 2.3.0, Aug | MIT | No formal audit | None found | Watch |

**Platforms.** OpenMLS tests on Windows and macOS and *builds* but does not test Android ([README](https://github.com/openmls/openmls)). Pure Rust crates should be simple to cross-compile **[Inference]**. I built nothing. Every candidate needs an Android and Windows CI run, including aarch64 test vectors, given the libcrux bug above.

**New crates to avoid.** Several "PQ ratchet" crates have appeared, such as `rusty-ratchet` (MPL-2.0, first published 23 Dec 2026), `pq-ratchet` (GPL-3.0) and `ic-ratchet` (AGPL-3.0). All are new with little use, and I found no audit of any.

### What AGPL means here
- Linking libsignal or SPQR would normally require the combined application to be distributed under AGPL-3.0, including offering source to network users of a modified server. For an open, transparent project that may be welcome.
- The costs: nobody can embed our core in a permissive or proprietary app, in-process plugins may be pulled into the licence, and changing later requires replacing the crypto core. Plugins in separate WASM or process sandboxes are a less clear case. **[Inference]**
- Signal's *specifications* are public, so an independent implementation is possible without its code. That is new cryptographic code and must be budgeted as such.
- **Decide the licence before choosing the 1:1 library.**

---

## 7. Real failures and their lessons

| Case | What happened | Lesson for us |
|---|---|---|
| **Matrix, "Nebuchadnezzar"** 2022 ([site](https://nebuchadnezzar-megolm.github.io/)) | A malicious homeserver could add users or devices to encrypted rooms, because membership was not authenticated end to end | Membership must be signed by members, never asserted by a node |
| **Matrix SDK** Dec 2026 ([example](https://github.com/matrix-org/matrix-rust-sdk/security/advisories/GHSA-f7mj-mq4w-h54w)) | Four critical bugs let a server insert its own master key during recovery, emoji or QR verification | Verification flows are the most dangerous code. Model them as explicit state machines and test against a hostile server |
| **Megolm** ([limitations](https://gitlab.matrix.org/matrix-org/olm/-/blob/master/docs/megolm.md)) | A leaked session exposes all its later messages; replay and consistency are left to the app | Rotate sender keys often and by default; bind message index and history |
| **Telegram MTProto** 2021 ([site](https://mtpsym.github.io/)) | Home-made protocol allowed reordering and depended on fragile client code; not end-to-end by default | No home-made primitives. End-to-end always on, with no weaker mode that looks the same |
| **Threema** 2023 ([site](https://breakingthe3ma.app/)) | Seven attacks, including one that crossed two sub-protocols using the same keys; no FS or PCS | One key, one purpose. Separate labels in every derivation |
| **Session** | Dropped forward secrecy when leaving the Signal protocol ([Soatok](https://soatok.blog/2025/01/14/dont-use-session-signal-fork/)). In 2026: impersonation, replay and timestamp forgery ([WOOT '26](https://eprint.iacr.org/2026/1247)). V2 brings FS and PQ back, unreleased as far as I found | Decentralisation is no reason to drop ratcheting. Authenticate both parties and bind counters |
| **Signal** 2026 ([2026/484](https://eprint.iacr.org/2026/484)) | Two message-injection attacks from features added around the core | Even the best core fails at its edges. New features need their own threat model |
| **White Noise** 2026 ([audit](https://leastauthority.com/wp-content/uploads/2026/03/Least-Authority-White-Noise-MDK-Final-Audit-Report.pdf)) | Several critical findings in the layer around MLS: missing admin checks, message author not tied to MLS sender | An audited library does not make the application secure |
| **OpenMLS** 2026 ([advisory](https://github.com/openmls/openmls/security/advisories/GHSA-8x3w-qj7j-gqhf)) | Truncated authentication tags accepted | Add negative tests: every field truncated, emptied, repeated |

---

## 8. Recommendation

### Recommended design

**One strong pairwise channel, and everything else built from it.** Confidence: high for hybrid PQ and for avoiding decentralised MLS now; medium for sender keys as the first group design; medium-low for the exact PQ identity construction.

| Layer | Choice |
|---|---|
| Identity | Composite key: ML-DSA-65 **and** Ed25519, both must verify. Signs device lists and prekeys only |
| 1:1 start | PQXDH-shaped handshake: X25519 + ML-KEM (1024 where size allows, else 768), optional pre-shared secret from QR, full transcript binding |
| 1:1 ongoing | Triple Ratchet with encrypted headers. PQ cannot be turned off |
| Groups up to about 100 devices | Sender keys over pairwise channels. New key on every removal, on a timer, and after N messages. Throwaway signing key per sender and epoch. Messages hash-link to predecessors |
| Membership | Signed causal graph, strong-removal rule, no server authority |
| Larger groups | Later: OpenMLS with a hybrid PQ suite and a replaceable ordering node chosen by the group. The user sees that this group depends on that node |
| LoRa and similar | Symmetric epochs exported from the above (section 4) |
| Attachments | Random key per file, chunked AEAD, reference inside the message |
| Symmetric primitives | XChaCha20-Poly1305 or ChaCha20-Poly1305 with 16-byte tags, HKDF with SHA-512 |
| Transport links | Noise-style or TLS 1.3 with hybrid ML-KEM, as a second layer. Never the only one |

**Why this and not MLS first.** Partition tolerance is a core requirement, and sender keys meet it without research-grade code. There is one hard cryptographic object to review instead of two. The price is linear cost and weaker healing: a stolen sender key exposes that sender's messages until it is rotated.

**Implementation path.**
- *If AGPL-3.0 is acceptable:* wrap libsignal's protocol crate and SPQR behind our own interface, pinned to a commit.
- *If not:* write the Triple Ratchet from Signal's public specs over vetted primitives, test it against libsignal in CI, and pay for a review before any release. Do **not** quietly fall back to plain vodozemac: that is classical only.

**Interfaces to fix now,** so choices stay reversible: `PairwiseChannel`, `GroupCrypto`, `MembershipLog`, `RadioEpoch`, and a versioned suite identifier with downgrade protection. Plugins must never see keys, only decrypted content they are permitted to read.

### Alternative A: MLS everywhere, with permissive licences

OpenMLS for all chats, using a hybrid KEM suite and an ML-DSA credential, one ordering node per group with deterministic tie-breaking, and rejoin after forks.

- **Better at:** large groups, healing, standards, MIT licence, a recent audit, interoperability.
- **Worse at:** partitions. Two halves of a split group cannot both change members and then merge cleanly. PQ suites are not final, two-party async use is undefined, and commits are too large for LoRa.
- **Choose it if** large communities matter more than operation during shutdowns, or if AGPL and a custom ratchet are both rejected.

### Alternative B: decentralised group agreement (watch, do not build on yet)

DMLS, DiMLS or p2panda's DCGKA. The best long-term fit. Reconsider when one of them has an independent audit, a PQ mode and a living specification. p2panda is closest to our needs in licence and shape.

### Rejected
Any classical-only scheme; Megolm for new work; Keyhive for chat (no forward secrecy, though it suits shared documents); per-message identity signatures; CTIDH; new primitives of our own.

---

## 9. Open questions

1. **Which algorithm did the labs break, and how badly?** If it is confirmed that Curve25519 is affected, the X25519 half becomes decorative and a second, non-lattice KEM may be needed. This is the largest external uncertainty.
2. AGPL or permissive? It blocks the 1:1 choice.
3. What is the largest group we must support, and must it work while partitioned?
4. Do new members see history? This conflicts with forward secrecy and changes the group design.
5. How is authorship proven in LoRa groups?
6. How long may skipped keys be kept? A message arriving after three weeks needs three-week-old keys. Suggested start: limits by count *and* by age, shown in settings.
7. Is hiding a user's devices from contacts a version 1 requirement?
8. Should very sensitive chats offer a stronger profile (ML-KEM-1024, mandatory pre-shared secret, no backup)?

## 10. Prototype, and what an outside cryptographer must review

**Prototype first**
1. Triple Ratchet under loss, reordering and month-long delay: healing time and stored keys.
2. Sender-key groups in a simulator with random partitions and concurrent add/remove, checking that all members converge. Matrix found this the most useful tool for its own work ([post](https://matrix.org/blog/2026/12/24/metadata-private-matrix/)).
3. The same scenarios on OpenMLS with a PQ suite, for real numbers against alternative A.
4. The 25-byte radio frame on real LoRa hardware.
5. Android and Windows builds of each backend, with test vectors on aarch64.
6. Hostile-node tests for device linking, recovery and verification.

**Outside review required before any release that claims security**
1. The composite-identity handshake: binding, domain separation, downgrade, and combining a pre-shared secret.
2. Sender keys: rotation rules, signatures and concurrency, ideally against the Sender Keys+ analysis.
3. The radio epoch mode and its group authenticity.
4. Membership-graph rules, including mutual removal and backdated operations.
5. Any independent Triple Ratchet code, line by line.

Use Tamarin or ProVerif for the handshake, membership and verification flows. Budget for a design review *before* implementation and a code audit after.

## 11. What I could not verify

- The NSA advisory itself: the site refused access. I relied on quotations.
- The vodozemac all-zero check: I did not confirm in which release, if any, it shipped.
- The Trail of Bits SimpleX report and the BeeKEM and DCGKA ePrint PDFs in full. I used the project's findings page, abstracts, documentation and the published DCGKA paper.
- Signal's reaction to the December news, or any plan for PQ identity keys: none found. Libsignal added PQ device linking on 18 December ([release notes](https://github.com/signalapp/libsignal/releases/tag/v0.110.0)).
- Whether Session V2 has shipped, and XMTP's PQ audit status.
- Items tagged **[Secondary]** rest on search summaries or reporting. Check them before quoting them elsewhere.

---

## Sources

**Curve and lattice news**
- https://www.anthropic.com/news/joint-statement-cryptography
- https://words.filippo.io/nsa-advisory/ and https://words.filippo.io/crqc-timeline
- https://cirg.org/statements/1/
- https://labs.cloudsecurityalliance.org/research/csa-research-note-nsa-immediate-pqc-directive-private-disclo/
- https://postquantum.com/security-pqc/256-bit-elliptic-curves-broken/
- https://www.schneier.com/blog/archives/2026/12/new-cryptanalytic-results-against-ecc.html
- https://lwn.net/Articles/1110270/
- https://eprint.iacr.org/2026/3187 , https://hexagonmath.org/2612.02490v1 , https://hexagonmath.org/2612.03048v1

**Specifications and drafts**
- https://signal.org/docs/specifications/pqxdh/ , /doubleratchet/ , /mlkembraid/ ; https://signal.org/blog/spqr/ ; https://signal.org/blog/introducing-secure-backups/
- https://www.rfc-editor.org/rfc/rfc9420.html , https://www.rfc-editor.org/rfc/rfc9750.html
- IETF drafts at https://datatracker.ietf.org/doc/ : draft-ietf-mls-pq-ciphersuites, draft-ietf-mls-combiner, draft-ietf-mls-virtual-clients, draft-kohbrok-mls-dmls, draft-kohbrok-mls-two-party-profile, draft-xue-distributed-mls, draft-xue-mls-decentralized, draft-robert-mls-slim, draft-sullivan-mls-attachments, draft-connolly-cfrg-xwing-kem, draft-ietf-keytrans-architecture
- FIPS 203, 204, 205 at https://nvlpubs.nist.gov/ ; FN-DSA plan: https://groups.google.com/a/list.nist.gov/g/pqc-forum/c/7z-y5qp-W2Y/m/a11CmUsuBQAJ ; https://falcon-sign.info/
- https://github.com/simplex-chat/simplexmq/blob/stable/protocol/pqdr.md
- https://gitlab.matrix.org/matrix-org/olm/-/blob/master/docs/megolm.md
- https://github.com/meshtastic/protobufs/blob/master/meshtastic/mesh.proto

**Papers**
- https://eprint.iacr.org/ : 2020/1281, 2022/559, 2023/394, 2023/793, 2023/1385, 2024/702, 2024/741, 2025/078, 2025/554, 2025/1090, 2026/484, 2026/1010, 2026/1247, 2026/1434, 2026/1513
- https://www.cl.cam.ac.uk/~arb33/papers/WeidnerEtAl-DecentralisedGroupKeyAgreement-CCS2021.pdf
- https://www.usenix.org/node/320826 , https://www.usenix.org/node/320748
- https://www.ndss-symposium.org/ndss-paper/improving-signals-sealed-sender/
- https://arxiv.org/abs/2606.26486 , https://arxiv.org/pdf/2611.12479

**Audits, attacks, advisories**
- https://blog.openmls.tech/SRL-OpenMLS_security_assurance_assessment.pdf
- https://leastauthority.com/wp-content/uploads/2026/03/Least-Authority-White-Noise-MDK-Final-Audit-Report.pdf
- https://github.com/simplex-chat/simplex-chat/blob/master/blog/20261123-trail-of-bits-security-audit-2026-findings.md
- https://nebuchadnezzar-megolm.github.io/ , https://mtpsym.github.io/ , https://breakingthe3ma.app/ , https://soatok.blog/2025/01/14/dont-use-session-signal-fork/
- https://matrix.org/blog/2026/02/analysis-of-reported-issues-in-vodozemac/
- https://github.com/matrix-org/matrix-rust-sdk/security/advisories , https://github.com/rustsec/advisory-db

**Projects**
- https://matrix.org/blog/2026/12/24/metadata-private-matrix/
- https://p2panda.org/2025/02/24/group-encryption.html , https://github.com/p2panda/p2panda
- https://github.com/inkandswitch/keyhive
- https://github.com/signalapp/libsignal , https://github.com/signalapp/SparsePostQuantumRatchet , https://github.com/matrix-org/vodozemac , https://github.com/openmls/openmls , https://github.com/awslabs/mls-rs , https://github.com/RustCrypto , https://github.com/dalek-cryptography/curve25519-dalek , https://github.com/aws/aws-lc-rs , https://github.com/celabshq/libcrux , https://github.com/mcginty/snow , https://github.com/jmlepisto/clatter
- https://www.apple.com/newsroom/2026/05/end-to-end-encrypted-rcs-messaging-begins-rolling-out-today-in-beta/

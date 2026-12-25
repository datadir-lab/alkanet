# Anonymity and metadata-protecting transports

Research date: 2026-12-25. Scope: native desktop, macOS and Android client in Rust, no browser. LoRa and local mesh are out of scope here except where they affect fallback policy.

How to read this document:

- **[F]** fact from a source I opened. **[S]** taken from a search-result summary; the page itself was not opened. **[I]** my inference.
- Confidence is High / Medium / Low.
- Vendor claims are labelled as such.

## 1. Key findings

1. **Ship Tor first, through embedded Arti, as a client only.** `arti-client` 0.49.0 / `arti` 2.9.0 (2026-12-01) is actively released, embeddable and MIT/Apache-2.0. Connecting to onion services, vanguards, bridges and pluggable transports are all in the non-experimental feature set. (High)
2. **Do not host onion services on users' devices with Arti yet.** The config file shipped in 2.9.0 still says "Some of the security features needed for onion service privacy are not yet implemented". Proof-of-work and restricted discovery are still experimental features. Hosting on phones is also the worst case for battery. (High that the warning exists; Medium on the exact remaining gaps)
3. **So put a store-and-forward relay between the two parties.** Both clients dial out over Tor to per-contact, one-way queues on relays reachable at onion addresses. This avoids device-hosted onion services and solves offline delivery. It costs a relay that sees queue activity. (Medium-High, inference)
4. **Mixnets are the only option here designed against a global passive observer, but default cover traffic is not viable on phones.** Measured on one real phone: a Loopix-style client used up to 30 extra battery points in 12 hours on 4G. With Nym's default parameters it drained the battery completely after 12 hours. Tor used about 4 points. (High for that device; Medium in general)
5. **Nym is the only realistic mixnet candidate today, and it belongs on desktop, opt-in, for text.** Its active mixing set is small: 60 mix nodes when I queried it. A peer-reviewed NDSS 2026 paper shows an adversary with 5-10% of mix nodes defeats anonymity for flows above roughly 30 MB / 4 MB. (High)
6. **P2P with hole punching (iroh, libp2p) is a performance feature, not a privacy feature.** It reveals each user's IP to the contact. It must be off by default, and it must never be a fallback for Tor. (High)
7. **Network anonymity does not fix application-layer leaks.** Delivery receipts broke sealed sender in as few as 5 messages, even for Tor users. Silent receipts let strangers track device state. Receipts need contact-only, delayed or batched, and optional semantics. (High)
8. **Push tokens are a live legal channel.** Apple reported 489 government push-token requests worldwide in July-December 2025 and supplied data in 68% of them. Default Android delivery should not depend on FCM. (High)
9. **Fail closed.** If the chosen transport fails, queue the message and say so. Never send over a weaker transport without an explicit user decision. (Recommendation)

## 2. Threat vocabulary used below

| Adversary | Position |
|---|---|
| Contact | The person you chat with, possibly hostile |
| Local observer | Your ISP, Wi-Fi operator, employer, mobile carrier |
| Relay operator | Runs the mailbox/queue/gateway you use |
| Network insider | Runs some Tor relays or mix nodes |
| GPA | Global passive adversary: sees traffic on both ends |
| Push provider | Google or Apple |

## 3. Tor

### 3.1 State of Arti

| Item | State at 2026-12-25 | Confidence |
|---|---|---|
| Version, cadence | 2.9.0 on 2026-12-01; roughly monthly releases in 2026 ([2.8.0](https://blog.torproject.org/arti_2_8_0_released/), [2.9.0](https://blog.torproject.org/arti_2_9_0_released/)) [F] | High |
| Licence, MSRV | MIT OR Apache-2.0, Rust 1.92 ([crates.io](https://crates.io/crates/arti-client)) [F] | High |
| Embedding | `arti-client` is the library entry point. APIs of the `arti` binary crate were all marked experimental in [2.0.0](https://blog.torproject.org/arti_2_0_0_released/) [F] | High |
| API stability | "the APIs for this crate are not all yet completely stable"; the library can call `exit(1)` if the consensus declares it obsolete ([docs.rs](https://docs.rs/arti-client/0.49.0/arti_client/)) [F] | High |
| Onion service client | Feature `onion-service-client`, on by default in the `arti` binary, not experimental ([docs.rs](https://docs.rs/crate/arti/2.9.0)) [F] | High |
| Onion service hosting | Feature `onion-service-service`, not in the experimental group, but carries the privacy warning discussed below [F] | High |
| Vanguards | Implemented; "auto" means lite vanguards, "full" is available ([example config in the 2.9.0 crate](https://docs.rs/crate/arti/2.9.0/source/src/arti-example-config.toml)) [F] | High |
| Proof-of-work (`hs-pow-full`) | Experimental, off by default (`enable_pow = false`), pulls in **LGPL** dependencies ([tor-hsservice README](https://docs.rs/crate/tor-hsservice/0.49.0)) [F] | High |
| Restricted discovery (client authorization) | Experimental ([arti-client features](https://docs.rs/crate/arti-client/0.49.0/features)) [F] | High |
| Congestion control, Counter Galois Onion | Always enabled since [2.6.0](https://blog.torproject.org/arti_2_6_0_released/); described as experimental on *onion service* circuits in [2.5.1](https://blog.torproject.org/arti_2_5_1_released/) (August 2026); I found no later statement that this was stabilised for onion services [F] | High / Medium |
| Relay support | In development, not needed by us [F] | High |

**Is hosting safe?** The sources conflict, so be careful:

- The 2.9.0 example config says some security features needed for onion service privacy are not yet implemented, and points to `doc/OnionService.md` ([source](https://docs.rs/crate/arti/2.9.0/source/src/arti-example-config.toml)). [F]
- The newest copy of that document I could open is an [archive from 2025-09-26](https://web.archive.org/web/20250926220914/https://gitlab.torproject.org/tpo/core/arti/-/raw/main/doc/OnionService.md). It says hosting is "suitable for testing and experimentation only" and lists missing vanguards, missing DoS protection and missing circuit padding. [F]
- That document was already partly out of date, since vanguards and client authorization exist in the code now. Circuit padding, and whether PoW will be made stable, remain open. [I]
- The live document returned HTTP 403 to me. **Read it by hand before deciding.**

**Security churn is high.** [Arti 2.7.0](https://blog.torproject.org/arti_2_7_0_released/) (2026-10-01) fixed "low- to high-severity security issues" and urged upgrades "especially those running onion services". 2.5.0, 2.8.0 and 2.9.0 also carried security fixes. [F] C Tor had the same experience: [0.4.9.12](https://openwall.com/lists/oss-security/2026/09/24/1) (2026-09-08) was another multi-fix security release, partly driven by LLM-assisted bug finding, including a bug letting a hostile cache influence which relays a client uses. [F] Plan for a client that can ship an Arti update within days. [I]

### 3.2 Mobile

- The Tor Project's own [Tor VPN Beta for Android](https://blog.torproject.org/tor-vpn-beta/) runs on Arti and reports improved reliability and WebTunnel bridges. This is the best evidence that Arti works on Android. It is still labelled beta. [F]
- Its Rust tunnel layer and Arti integration were [audited by Cure53](https://blog.torproject.org/code-audit-tor-vpn/) (work done June 2025, published 2026-04-15). The post reports no fundamental issue in tunnel establishment, plus input validation and DNS weaknesses. [F] That audit covers the VPN app and Onionmasq, not Arti as a whole. [I]
- The Tor VPN post says congestion control is missing from Arti, while Arti release notes say it has been always on since 2.6.0. I trust the release notes. The post's publication date also conflicts with press coverage.
- [Arti Mobile](https://gitlab.com/guardianproject/tormobile/arti-mobile) (Guardian Project) provides Android/iOS bindings; last activity 2026-07-07. [F] We do not need it: with a Rust core we link `arti-client` directly. [I]
- [bitchat](https://github.com/permissionlesstech/bitchat) ships an embedded Arti library in a messenger, on by default for internet traffic on Apple platforms. [F] It is a useful code reference, not proof of security. [I]

### 3.3 Battery and long-lived connections

- The only rigorous measurement found is [Hugenroth and Beresford, USENIX Security 2023](https://www.usenix.org/system/files/usenixsecurity23-hugenroth.pdf). Tor (C Tor via Orbot) without connection padding cost about **3.6-4 extra battery points per 12 hours on 4G**, under 0.1 on Wi-Fi. *Full* connection padding raised that to 30 points on 4G. One phone model only. [F]
- No equivalent measurement exists for Arti that I could find. (Gap)
- Hosting an onion service needs introduction circuits kept open, which works against deep sleep, and Briar holds a wake lock while Tor runs ([tor-dev thread](https://lists.torproject.org/mailman3/hyperkitty/list/tor-dev@lists.torproject.org/message/PZCUDQRUXTKZAFI5FFUFUICJIEZA73QY)). [S] This supports finding 2.

### 3.4 Bridges and pluggable transports

- `arti-client` supports bridges and pluggable transports as non-experimental features. Transports run as **external managed programs** configured under `[bridges.transports]`. [F]
- Practical consequence: obfs4, Snowflake, WebTunnel and Conjure clients are Go programs. On desktop, bundle signed binaries. On Android, [IPtProxy](https://github.com/tladesignz/IPtProxy) (MIT, release 5.10.0 on 2026-12-03) packages them as a library. [F for maintenance status; S/I for contents and fit]

| Transport | What it does | Current evidence |
|---|---|---|
| obfs4 | Looks like random bytes | Supported by Arti config. Weak where censors use allowlists [I] |
| Snowflake | Hops through volunteers' browsers | Most used in Iran ([Tor, Dec 2025](https://blog.torproject.org/staying-ahead-of-censors-2025/)) [F] |
| WebTunnel | Looks like ordinary HTTPS | Key tool in Russia, but censors listed most distributed bridges from June 2025 (same post) [F] |
| Conjure | Uses unused ISP address space | Roll-out was *planned* for 2026 (same post) [F]. I found no confirmation of general availability |

No single transport is durable. Ship at least WebTunnel, Snowflake and obfs4, let users paste bridge lines, and make transport updates independent of app releases where the platform allows. [I]

### 3.5 Known limits of Tor

- **Correlation.** Tor does not defend against an observer at both ends. [SUMo, NDSS 2024](https://www.ndss-symposium.org/ndss-paper/flow-correlation-attacks-on-tor-onion-service-sessions-with-sliding-subset-sum/) shows cooperating ISPs can deanonymize onion service sessions by flow correlation. [F] Newer machine-learning work, [RECTor](https://arxiv.org/abs/2512.00436), claims better true positive rates under noise. [S]
- **Guard discovery against messengers is real.** The Tor Project believes one user of the retired **Ricochet** messenger was fully deanonymized this way. The onion descriptor revealed when the user was online, and the client lacked vanguards ([Tor blog](https://blog.torproject.org/tor-is-still-safe/)). [F] The [vanguards specification](https://spec.torproject.org/vanguards-spec/) notes the attack also applies to *clients* made to open many onion connections, and that purchased netflow data has been used for this. [F] Lesson: a messenger must not let a stranger trigger unlimited circuits or observe online state. [I]
- **DoS.** Onion services cannot rate-limit by IP. PoW, introduced in [Tor 0.4.8](https://blog.torproject.org/introducing-proof-of-work-defense-for-onion-services), is the main defence. [F] Relay operators should host on C Tor with PoW and vanguards until Arti's equivalents are stable. [I]
- **Retracted evidence.** A 2026 preprint on intersection attacks against introduction circuits ([arXiv 2602.23560](https://arxiv.org/abs/2602.23560)) appears in searches but was **withdrawn by its author**. Do not cite it.
- **Size of the crowd.** About 2.5 million estimated daily directly connecting users and about 10,000 relays in mid/late December 2026 ([users](https://metrics.torproject.org/userstats-relay-country.html), [relays](https://metrics.torproject.org/networksize.html)). [F] This is by far the largest anonymity set among the options here. [I]

## 4. Mixnets

### 4.1 Nym

**Network state** (queried 2026-12-25 from the public [Nym API](https://validator.nymtech.net/api/v1/nym-nodes/rewarded-set)):

- 1,178 bonded nodes, 884 described. [F]
- Active set: 80 entry gateways, 100 exit gateways, and **three mixing layers of 20 nodes each (60 total)**. [F]
- 5% of 60 is **three machines**. This is the most important number for judging Nym. [I]
- Self-declared locations of the 60 mix nodes spread over about 20 countries; 21 did not declare one. [F] I did not determine how many distinct operators stand behind them. (Gap)

**Who runs it.** Token-bonded operators, selected and rewarded through the NYM token. Nym also runs delegation and service grant programmes ([operator changelog](https://nym.com/docs/operators/changelog)). [F] Company influence over the active set is therefore plausible, but I did not measure it. [I]

**Token and payment.**

- Nym's docs say SDK usage is "currently free for development and testing", and that "SDK integrations currently connect to the Mixnet without requiring credentials" ([docs](https://nym.com/docs/network/cryptography/zk-nym/zk-nym-overview)). [F]
- The paid product (NymVPN) uses zk-nym credentials that unlink payment from traffic. [F, vendor claim on the unlinkability]
- Free access is a policy, not a protocol guarantee. A design that depends on it can break overnight. [I]

**SDK.** `nym-sdk` 4.0.0 (2026-12-13), Apache-2.0, native Rust ([crates.io](https://crates.io/crates/nym-sdk)). It went from 1.21.6 (September) to 3.0.0 (2026-11-20) and 4.0.0 (2026-12-13), so expect API churn. [F for versions; I for churn] Mixnet, Stream and SOCKS modules are described as stable by the [vendor](https://nym.com/docs/developers/rust). [F]

**Bandwidth.** Default clients emit about 55 packets per second *even when idle*, with a real-data ceiling near 100 KB/s, and the docs advise not changing this ([docs](https://nym.com/docs/developers/what-is-a-nym-client)). [F] At [2,413 bytes per packet](https://www.petsymposium.org/popets/2026/popets-2026-0055.pdf) that is about 133 KB/s, or **about 11.5 GB per day upload**, before returning cover traffic. [I, arithmetic]

**Latency.** Nym's Harry Halpin wrote in March 2026 that the mixnet "is often slower than Tor", with a new cover traffic scheme planned ([roadmap](https://nym.com/blog/nym-roadmap-2026)). [F] I found no independent end-to-end latency measurement for 2026. (Gap) User research suggests mean delays of 1-4 s stay usable for text collaboration, 7 s is awkward and 10 s harmful ([Davitt et al., Jan 2026](https://arxiv.org/abs/2601.17845)). [F]

**Independent and peer-reviewed criticism.**

- [Rahimi, NDSS 2026](https://www.ndss-symposium.org/wp-content/uploads/2026-f2384-paper.pdf): because Nym routes each packet independently, an adversary with 10% / 5% of mix nodes can "entirely nullify" anonymity for client-destination pairs exchanging more than about 4 MB / 30 MB. [F] For us: text is fine for a long time, media is not. [I]
- [Jollès et al., PoPETs 2026](https://www.petsymposium.org/popets/2026/popets-2026-0055.pdf), co-authored by Nym staff: default Nym gives website fingerprinting protection "only marginally better than that of Tor", because incoming traffic is not padded. It also notes continuous cover can hide small sporadic traffic such as instant messages. [F]

**Offline delivery.** The entry gateway is the mailbox: it stores packets while the client is offline and appears in the Nym address ([docs](https://nym.com/docs/developers/what-is-a-nym-client)). [F] The gateway therefore sees the client's IP and online times unless reached over Tor. [I]

### 4.2 Katzenpost / Echomix

- The strongest design on paper. All traffic is round trips to randomly chosen services, so clients have no persistent relationship with a provider. The [Echomix paper](https://arxiv.org/abs/2501.02933) argues this fixes receiver observability in Loopix. [F, authors' claim]
- Pigeonhole storage with BACAP capabilities offers unlinkable asynchronous messaging, very close to our offline delivery needs. [F, authors' claim]
- Example deployment figures from the paper: 0.2 s mean delay per hop gives 1.8 s average round trip, and about 77 KB/s in each direction with 30 KB payloads. [F]
- Status: "**pre-alpha and has not been audited**" ([README](https://github.com/katzenpost/katzenpost)); latest release v0.0.113 on 2026-11-25; AGPL-3.0. [F]
- The public network *namenlos* lists **7 mix nodes, 4 gateways, 6 authorities, 4 storage nodes** ([status page](https://status.namenlos.network), 2026-12-25). [F] The anonymity set is negligible today. [I]
- The project's [threat model](https://katzenpost.network/docs/threat_model/) admits no current countermeasure for n-1 attacks. [F]
- Integration: Go daemon plus a Rust thin client (`katzenpost_thin_client` 0.0.25, AGPL-3.0-only). [F] The AGPL client library would constrain our licence if linked. [I]

**Verdict:** borrow the ideas (random service selection, BACAP-style unlinkable boxes), do not ship the network. Re-evaluate yearly.

### 4.3 Others

| Project | Finding | Verdict |
|---|---|---|
| HOPR | GPL-3.0, active repo ([4.0.0-rc.4, May 2026](https://github.com/hoprnet/hoprnet/releases)) [F]. Reports cite roughly 500 nodes in early 2025, and a funding proposal said the network was unlikely to sustain hundreds of users at tolerable latency ([GIP-122](https://forum.gnosis.io/t/gip-122-should-gnosisdao-support-the-continued-development-of-gnosis-vpn-to-bring-it-to-market/9706)) [S] | No: token-dependent, VPN-focused |
| cMix / xx network | xx messenger reported unmaintained by a [community blog](https://armchairancap.pages.dev/docs/intro) [S]. Little public activity found | No (Medium confidence) |
| Loopix | Research design that Nym builds on. Provider nodes see when clients are online [F, per the Echomix paper] | Design reference |

### 4.4 Cost of cover traffic on phones

From [Hugenroth and Beresford](https://www.usenix.org/system/files/usenixsecurity23-hugenroth.pdf), extra battery points over 12 hours: [F]

| Configuration | 4G | Wi-Fi |
|---|---|---|
| Tor, no padding | 3.6 | <0.1 |
| Loopix, 20 KiB every 2 s | 30.0 | 4.8 |
| Loopix, 20 KiB every 20 s | 16.8 | 4.8 |
| Loopix, every 200 s | 6 | 2.4 |
| Nym defaults, mixed use over a day | battery empty after 12 h | (same test) |

Radio wake-ups dominate, cryptography is negligible. Fewer, larger packets help a lot. [F] A phone mixnet mode is only plausible as "on Wi-Fi and charging" or with message delays of minutes. [I]

## 5. Other overlays and P2P stacks

| Stack | Status (Dec 2026) | Protects | Leaks / limits |
|---|---|---|---|
| **I2P** | Java [2.14.1](https://github.com/i2p/i2p.i2p/releases) (2026-11-06), i2pd 3.0.0 (2026-10-20). Embeddable Rust router [emissary](https://github.com/eepnet/emissary) 0.4.0, MIT [F] | IP from contact and from single relays | No timing defence. Small network: 15,000-20,000 devices per day by its founder's estimate. A botnet joining as nodes [disrupted it in Feb 2026](https://krebsonsecurity.com/2026/02/kimwolf-botnet-swamps-anonymity-network-i2p/) [F] |
| **Lokinet / Session Router** | Now [Session Router](https://github.com/session-foundation/session-router) 1.1.0 (2026-10-16), GPL-3.0, C++ [F]. The foundation behind it nearly closed in 2026 for lack of funds ([report](https://itsfoss.com/news/session-call-for-donations/)) [S] | IP, via onion routing over staked nodes | Low latency, so no GPA protection. Token-gated relays, funding risk [I] |
| **Veilid** | `veilid-core` 0.6.0 (2026-12-15), MPL-2.0, Rust, very active ([changelog](https://gitlab.com/veilid/veilid/-/blob/main/CHANGELOG.md)) [F] | IP, *if* private and safety routes are used ([design](https://veilid.com/how-it-works/private-routing/)) [S] | No audit found. Network size unknown. Every node is a DHT participant. No GPA protection [I] |
| **Yggdrasil** | 0.5.16 (2026-12-20), Go [F] | Content only | Its [FAQ](https://yggdrasil-network.github.io/faq.html): anonymity "is not a goal". Direct peers see your IP; not externally audited, still "alpha" [F] |
| **libp2p** | `rust-libp2p` 0.57.1 (2026-10-15), MIT [F] | Content only | Identify, DHT and address exchange spread IPs and stable peer IDs [I] |
| **iroh** | 1.7.0 (2026-12-10), MIT/Apache-2.0 [F] | Content only | Direct connections expose both IPs. Relays see who talks to whom, IPs, timing and volume. Publishes key-to-relay records to a public DNS service by default ([docs](https://docs.iroh.computer/concepts/security-privacy)) [F] |

**Hole punching.** A study of 4.4 million attempts found 70% ± 7.1% success once relay and address discovery had already worked, with no meaningful difference between TCP and QUIC ([IMC '26](https://probelab.io/publications/large-scale-measurement-of-nat-traversal-for-the-decentralized-web-a-case-study-of-dcutr-in-ipfs/)). [F] About 30% still need a relay, so relays are not optional. Punching works *by* exchanging public IPs, so the leak is inherent. [I]

**iroh details that matter.**

- Relay-only is possible: `clear_ip_transports()` "Removes all IP based transports" in [1.7.0](https://docs.rs/iroh/1.7.0/iroh/endpoint/struct.Builder.html). The docs page that calls relay-only mode upcoming is out of date. [F] This hides IPs from the contact but not from the relay.
- The [Tor transport](https://docs.iroh.computer/transports/tor) is experimental, needs an external Tor daemon with its control port, and requires cookie authentication turned off. [F] Not suitable for shipping. [I]

**Verdict:** iroh is the best Rust choice for an optional "fast direct" mode between verified contacts and for LAN transfers. It is not an anonymity transport.

## 6. Attacks above the transport

| Attack | Evidence | Mitigation | Cost |
|---|---|---|---|
| **Statistical disclosure on sealed sender** | Two parties linkable "in as few as 5 messages", helped by automatic receipts; works against Tor and VPN users too ([NDSS 2021](https://www.ndss-symposium.org/ndss-paper/improving-signals-sealed-sender/)) [F] | No long-term recipient mailbox: separate one-way queues per contact, rotated | More queues to poll; more circuits if isolated |
| **Group variant** | Extended to groups in a short [2023 poster](https://arxiv.org/abs/2305.09799), proofs deferred [S] | Avoid server-visible fan-out bursts; stagger sends | Latency |
| **Silent receipt probing** | Reactions to non-existent messages trigger invisible receipts. Reveals online status, screen state, device count. Up to 20 probes/s on WhatsApp; 14-18% battery per hour drained. Signal affected too, with limits. No response from Signal as reported ([Careless Whisper v4](https://arxiv.org/html/2411.11194v4)) [F]. I found no confirmed fix | Receipts only to accepted contacts; validate references before acknowledging; random delay and batching; one receipt per account; rate limits; off switch | Slower ticks, less exact status |
| **Intersection over time** | Online/offline patterns narrowed down the Ricochet user ([Tor](https://blog.torproject.org/tor-is-still-safe/)) [F]. Katzenpost says full defence "is not practical" ([source](https://katzenpost.network/docs/threat_model/)) [F] | No presence feature by default; relay decouples send and receive times; scheduled fetches | Delay, some battery |
| **GPA correlation** | Section 3.5 | Mixing plus cover traffic; partial help from padding and delayed sends | Section 4.4 |
| **Push metadata** | Section 7 | Contentless wake-ups or no push provider | Battery or delay |
| **On-device notification storage** | In a 2026 US case, deleted Signal messages were reportedly recovered from the iPhone notification database ([404 Media](https://www.404media.co/fbi-extracts-suspects-deleted-signal-messages-saved-in-iphone-notification-database-2)) [S] | Generic notification text by default | Less convenient |

Fixed-size message padding should be universal. SimpleX uses fixed 16,384-byte transport blocks ([protocol](https://github.com/simplex-chat/simplexmq/blob/stable/protocol/simplex-messaging.md)). [F] Padding is cheap for text and expensive for media. [I]

## 7. Push notifications and Android background delivery

### 7.1 What push providers give to governments

- Apple, July-December 2025: **489 requests naming 867 tokens worldwide, data provided in 332 (68%)**. UK 290 requests; US 192 ([report, tables 6 and 13](https://www.apple.com/legal/transparency/pdf/requests-2025-h2-en.pdf)). [F] The first half of 2023 had 158 requests. [S]
- A token leads to the Apple Account: name, physical address, email. [F]
- Apple's US guidelines (October 2025) require a 2703(d) order or a search warrant ([guidelines](https://www.apple.com/legal/privacy/law-enforcement-guidelines-us.pdf)). [F] The same report still counts 63 of 192 US requests as *subpoenas*; Apple supplied data in 51% of US cases overall. [F]
- Google reportedly requires a court order but does not publish push figures separately ([TechCrunch](https://techcrunch.com/?p=2641632)). [S]

### 7.2 Android options without Google

| Option | Works in Doze | Who learns what | Notes |
|---|---|---|---|
| Foreground service with a persistent Tor connection | Yes, with battery-optimization exemption | Relay only, no third party | Default recommendation |
| [UnifiedPush](https://unifiedpush.org/developers/spec/android/) (spec AND_3.1.0) | Depends on the distributor app being exempt [I] | Push server sees endpoint, timing, size and the device's IP [I] | Payload must be encrypted per RFC 8291, max 4096 bytes [F]. Self-hostable |
| Periodic fetch | Partly: idle-allowed alarms fire at most once per 9 minutes [F] | Relay only | Best for battery, worst for latency. Hides precise online times [I] |
| FCM, contentless | Yes | Google learns app, device, timing [I] | Opt-in only, never in the FOSS build |

Android facts:

- Doze suspends network and ignores wake locks. Apps on the exemption list keep network and partial wake locks ([Android docs](https://developer.android.com/training/monitoring-device-state/doze-standby)). [F]
- Google's table lists a direct exemption request as **acceptable** for chat apps that cannot use FCM for technical reasons, and **not acceptable** if they could. [F] Tor-only delivery is a defensible reason, but Play review is a risk. [I]
- Foreground service type: `remoteMessaging` is described as moving text messages between a user's *devices*, so it does not clearly fit. `specialUse` is free-form and [reviewed by Play](https://developer.android.com/develop/background-work/services/fgs/service-types). [F] Expect `specialUse`. [I]
- `dataSync` is limited to 6 hours in 24 for apps targeting Android 15+ ([docs](https://developer.android.com/develop/background-work/services/fg-service-timeout)). [F] Do not use it.
- Vendor battery killers vary; the 2023 study tested one well-behaved phone. [F]

**Distribution risk.** Google's [developer verification](https://developer.android.com/developer-verification) began on 2026-09-30 for participating stores in Brazil, Indonesia, Singapore and Thailand, and expands globally "in 2027 and beyond". An "advanced flow" for unverified apps exists. [F] For a project that wants pseudonymous maintainers this may matter more than any transport choice. [I]

macOS and desktop can keep a normal connection open and do not need APNs. [I]

## 8. Offline delivery without identifying mailboxes

| Approach | Relay learns | Maturity | Fit |
|---|---|---|---|
| **SimpleX queues** (one-way, per contact) | Queue activity, recipient online times and IP without Tor; can link queues by connection, IP or timing. Cannot see the sender IP with private routing ([threat model](https://github.com/simplex-chat/simplexmq/blob/stable/protocol/security.md), rev. 2026-03-09) [F] | Large deployment. Trail of Bits audit published Nov 2026: 49 issues resolved, 12 partly, 14 others open or accepted at fix review ([post](https://simplex.chat/blog/20261121-simplex-chat-security-audit-trail-of-bits-security-process.html)) [F] | **Best model to adopt.** Code is Haskell and AGPL-3.0, so implement the idea in Rust [I] |
| **Cwtch servers** | By design cannot tell which group a message belongs to. Clients download *everything* ("naive PIR") ([docs](https://docs.cwtch.im/security/components/cwtch/server)) [F] | Deployed at small scale; newer Hybrid Groups are [experimental](https://docs.cwtch.im/blog/cwtch-1-17) [S] | Only for small, high-risk groups |
| **Briar Mailbox** | Owner's own spare device, reached over Tor ([Briar](https://briarproject.org/how-it-works/)) [F] | Deployed | Good optional self-hosted relay [I] |
| **PIR / oblivious message retrieval** | Ideally nothing | Fast-moving research: [InstantOMR](https://eprint.iacr.org/2025/2317), [Oblivious Signaling](https://www.usenix.org/node/320762), both USENIX Security '26 [S/F]. No production messenger found | Watch only |
| **Pigeonhole / BACAP** | Unlinkable random boxes (authors' claim) | Pre-alpha | Borrow for design [I] |

**A Tor circuit alone does not stop queue linking.** SimpleX itself notes that a relay can link queues used over one connection, and that full per-contact isolation costs traffic and battery ([v5.8 post](https://simplex.chat/blog/20240604-simplex-chat-v5.8-private-message-routing-chat-themes.html)). [F] Options: isolate circuits per profile by default and per contact on request, spread queues over several relays, and rotate queues. [I]

### Relay abuse control without accounts

- Privacy Pass architecture is an RFC ([RFC 9576](https://www.rfc-editor.org/rfc/rfc9576.html), June 2024): issue tokens after some check, redeem them unlinkably. [F]
- The rate-limited variant (ARC) that fits us best has an **expired** draft marked "Dead WG Document" ([datatracker](https://datatracker.ietf.org/doc/draft-ietf-privacypass-arc-protocol/)). [F] Do not build on it now.
- Practical first version: per-queue capability keys (only a contact can write), quotas per queue, PoW for creating queues, and optional blind-signed tokens for media storage. [I]
- Token limits: the issuer can partition users by key, and issuing and redeeming close in time can be correlated. Publish issuer keys in a transparency log. [I]

## 9. Fallback behaviour in real apps

| App | Behaviour | Lesson |
|---|---|---|
| Cwtch | v3 onion services "for all inter-node communication"; no clearnet fallback documented ([docs](https://docs.cwtch.im/security/components/connectivity/intro)) [F] | Simple and honest, but unusable where Tor is blocked |
| Briar | Tor for internet; Bluetooth, Wi-Fi or memory cards otherwise ([site](https://briarproject.org/how-it-works/)) [F] | The alternative is a *different* channel, not a weaker internet one |
| SimpleX | Three named fallbacks in code: allow direct, **allow only when the IP is protected**, prohibit ([source](https://github.com/simplex-chat/simplexmq/blob/stable/src/Simplex/Messaging/Client.hs)). iOS and terminal apps default to the middle one [F] | Good model: express the rule as a *property*, not a transport name |
| SimpleX calls | "Calls connect without the SOCKS proxy" ([guide](https://simplex.chat/docs/guide/privacy-security.html)) [F] | Side features silently break the promise. Every feature needs its own policy check |
| bitchat | Embedded Arti on by default ([README](https://github.com/permissionlesstech/bitchat)) [F]; described as fail-closed by a [third party](https://instagit.com/permissionlesstech/bitchat/what-is-the-implementation-strategy-for-tor-integration-in-bitchat-for-network-privacy.md) [S] | Fail-closed is feasible with embedded Arti |

## 10. What each adversary learns

Assumes E2EE content, and our relay design from section 11. "Yes" means they learn it. Synthesised from the sources above. [I]

| Transport | Contact learns your IP | Local observer sees | Relay operator sees | Network insider | GPA links both parties |
|---|---|---|---|---|---|
| **Direct P2P** (iroh, libp2p) | **Yes** | Contact's IP, timing, volume | Setup metadata, both IPs | n/a | **Yes, trivially** |
| **P2P stack, relay-only** | No | Relay IP, timing, volume | **Both IPs, who talks to whom** | n/a | Yes |
| **One relay, TLS, no Tor** | No | Relay IP, timing, volume | Your IP, queue activity | n/a | Yes |
| **Two-hop private routing** (SimpleX style) | No | First relay, timing, volume | First: sender IP, not queue. Second: queue and recipient IP | Two colluding relays link | Yes |
| **Tor to onion relay** | No | Tor use (bridges reduce this), timing, volume | Queue activity, timing; no IP | Guard sees your IP only. Guard plus relay side can correlate | **Likely yes** |
| **I2P** | No | I2P use, timing, volume | Queue activity; no IP | Higher Sybil risk (small network) | Likely yes |
| **Veilid with routes** | No | Veilid use, timing | n/a (DHT nodes see records) | Unquantified | Likely yes |
| **Nym mixnet, defaults** | No | Nym use, constant traffic pattern | Gateway: your IP and online times. Our relay: queue activity | 5-10% of mix nodes defeats large flows | Designed to resist; weakens with volume and time |
| **Katzenpost** | No | Mixnet use | Gateway: IP and online times | Very few nodes today | Designed to resist; tiny crowd |
| **FCM/APNs wake-up (added to any row)** | - | Push connection | - | - | **Provider links token to account, app and timing** |

## 11. RECOMMENDATION

### 11.1 Order of work

| Phase | Transport | Notes |
|---|---|---|
| **0** | `Transport` trait with a declared *property set*; deterministic in-memory test transport with loss, delay and failure injection | Enables TDD of the policy engine before any network code |
| **1 (default)** | **Tor via embedded `arti-client`**, dialling out only, to onion-addressed relays with one-way queues | Features: `onion-service-client`, `vanguards`, `pt-client`, `bridge-client`. Exclude `hs-pow-full` until its LGPL dependencies are reviewed. Relays hosted with C Tor |
| **1b** | Bridges: WebTunnel, Snowflake, obfs4 | Same milestone as phase 1, not later: without it, censored users have nothing |
| **2** | LAN direct and other local channels | No internet exposure. Local network still sees peers |
| **3** | Optional direct QUIC via iroh, per contact | For large media and calls. Both sides consent. Labelled "contact sees your IP address" |
| **4 (experimental)** | Nym, desktop only, text only | Behind a feature flag. Decide after our own latency, bandwidth and operator-concentration measurements |
| **Watch** | Arti onion hosting on desktop, Katzenpost, I2P via emissary, Veilid | Review every 6-12 months |
| **No** | Yggdrasil as a privacy layer, HOPR, xx network, Lokinet/Session Router | Reasons in sections 4 and 5 |

Confidence: phase 1 High, phase 1b High, phase 3 Medium, phase 4 Low-Medium.

### 11.2 Per-chat policy model

Describe transports by properties, not a single "security level". Tor and a mixnet differ in kind, and one ladder would hide that.

**Properties:** `hides_ip_from_contact`, `hides_ip_from_relay`, `hides_use_from_local_observer` (best effort only), `resists_global_observer`, `works_offline`, `third_party_push`.

**Policy per chat:**

| Field | Default | Meaning |
|---|---|---|
| `required` | hides IP from contact *and* relay | Minimum. A transport lacking any required property is never used |
| `preferred` | Tor | Order among permitted transports |
| `on_failure` | **hold** | Queue locally and show it. Alternatives: `ask` |
| `media` | same as text | May be stricter; never silently looser |
| `calls` | off until allowed | Calls need their own consent |
| `receipts` | contacts only, delayed and batched | Off is available |
| `isolation` | per profile | Per contact is optional |

**Rules:**

1. **Hold, do not downgrade.** There is no "auto" mode that lowers `required`.
2. An override applies to one message or a limited time, states the concrete consequence, and then expires. Do not offer "always".
3. The effective policy is the **stricter** of both sides, exchanged inside E2EE. Neither side can loosen the other's.
4. Checks are made **at the socket layer**. Code without a policy token cannot open a connection or resolve DNS. Plugins and bridges go through the same gate.
5. Adding obfuscation (Tor to Tor with a bridge) is not a downgrade and may be automatic. It is still shown, since contacting a bridge service has its own exposure.
6. A bridge to another network (Matrix, Telegram and so on) resets the guarantees. The chat must show the *weakest* link of the full path.
7. Log each message's actual transport locally so users can inspect it. Do not sync that log.

**Wording.** State who can see what, not adjectives:

- Tor: "Your contact and the relay cannot see your IP address. Someone watching both ends of the network might still link you."
- Direct: "Fast. **Your contact can see your IP address**, which can show your approximate location."
- Nym: "Experimental. Designed to resist wide network surveillance. Slower, and uses a lot of data."
- Held: "Not sent. Tor is unreachable. The message is waiting on this device."

Never use "anonymous", "untraceable" or a green shield. [I]

### 11.3 Testable guardrails

- CI test with packet capture: with Tor failing, zero packets leave for any non-Tor address, DNS included.
- Property test: for every transport failure sequence, the used transport always satisfies `required`.
- `cargo deny` rule: only the transport crate may depend on socket and DNS crates.
- Regression test: messages from unknown senders and invalid references never produce a receipt.
- Security release drill: shipping an Arti bump within 72 hours.
- Battery test on at least three phone vendors before each stable release.

## 12. Alternatives considered

- **Device-hosted onion services (Briar, Cwtch, Ricochet style).** No relay sees anything, but both must be online, battery cost is higher, online state is exposed, and Arti hosting still carries a warning. Reconsider for desktop once that warning is removed.
- **C Tor instead of Arti.** More mature hosting (full vanguards, PoW). Costs a C dependency, a separate process and more awkward Android integration. Keep as a contingency behind the trait. Running the system Tor over SOCKS also suits Tails and Whonix users and avoids Tor-over-Tor.
- **SimpleX-style two-hop routing instead of Tor.** Lower latency, works where Tor is blocked, and hides IPs between contacts. Weaker: both hops are chosen from a small relay set, and a relay still sees the user's IP. Good *second line* inside Tor, and possibly an explicit user-chosen mode later.
- **Adopt SimpleX protocol outright.** Interoperability and audits come free, but it ties us to their protocol evolution and AGPL code.
- **Nym by default.** Rejected: battery, 60-node active set, dependence on a token economy and free SDK access.

## 13. Open questions

1. **What exactly is still missing from Arti onion hosting?** Read the live `doc/OnionService.md`, or ask the Arti team.
2. What does Arti cost in battery on Android with one idle onion connection? No public data. Needs our own measurement.
3. How concentrated is control of Nym's 60 active mix nodes? Needs bond, delegation and network (ASN) analysis.
4. Will Nym keep SDK access free, and what will production integrators pay?
5. Will Google Play accept `specialUse` plus a battery exemption for a Tor messenger?
6. Who runs the default relays, and how do we avoid becoming the main metadata holder ourselves?
7. How do we distribute bridges without a central list that censors can harvest?
8. How will 2027 developer verification affect pseudonymous releases and F-Droid?
9. Do we need more than one Tor implementation in case of a serious Arti bug?

## 14. What I could not verify

- Live Tor GitLab pages (Arti changelog, `OnionService.md`, TROVE advisory list) returned 403. Arti claims rest on published crates, docs.rs and the blog. I do not know which 2.7.0 issue was rated high severity.
- No independent 2026 latency measurement of Nym or Tor onion services was found.
- General availability of Conjure, and current reachability of each transport in Iran, Russia or China.
- Whether WhatsApp or Signal have since fixed receipt probing. Absence of news is not proof.
- Details of the SimpleX 2026 audit report. I read the vendor's post, not the PDF.
- UnifiedPush server metadata exposure and Veilid's routing properties are based on design, not measurement.

## 15. Sources

**Tor and Arti**
- Arti releases: https://blog.torproject.org/arti_2_0_0_released/ , https://blog.torproject.org/arti_2_5_0_released/ , https://blog.torproject.org/arti_2_6_0_released/ , https://blog.torproject.org/arti_2_7_0_released/ , https://blog.torproject.org/arti_2_8_0_released/ , https://blog.torproject.org/arti_2_9_0_released/  , https://blog.torproject.org/arti_2_5_1_released/
- `arti-client` docs: https://docs.rs/arti-client/0.49.0/arti_client/
- `arti` 2.9.0 crate contents: https://docs.rs/crate/arti/2.9.0
- `tor-hsservice` README: https://docs.rs/crate/tor-hsservice/0.49.0
- OnionService.md, archived 2025-09-26: https://web.archive.org/web/20250926220914/https://gitlab.torproject.org/tpo/core/arti/-/raw/main/doc/OnionService.md
- Tor VPN Beta: https://blog.torproject.org/tor-vpn-beta/ ; audit: https://blog.torproject.org/code-audit-tor-vpn/
- Censorship 2025: https://blog.torproject.org/staying-ahead-of-censors-2025/
- Ricochet case: https://blog.torproject.org/tor-is-still-safe/
- Vanguards spec: https://spec.torproject.org/vanguards-spec/
- Onion PoW: https://blog.torproject.org/introducing-proof-of-work-defense-for-onion-services
- C Tor 0.4.9.12 notes: https://openwall.com/lists/oss-security/2026/09/24/1
- Tor Metrics: https://metrics.torproject.org/
- Arti Mobile: https://gitlab.com/guardianproject/tormobile/arti-mobile ; IPtProxy: https://github.com/tladesignz/IPtProxy

**Papers**
- Hugenroth, Beresford, USENIX Security 2023: https://www.usenix.org/system/files/usenixsecurity23-hugenroth.pdf
- Rahimi, NDSS 2026: https://www.ndss-symposium.org/wp-content/uploads/2026-f2384-paper.pdf
- Jollès et al., PoPETs 2026: https://www.petsymposium.org/popets/2026/popets-2026-0055.pdf
- Davitt et al., 2026: https://arxiv.org/abs/2601.17845
- Echomix, 2025: https://arxiv.org/abs/2501.02933
- SUMo, NDSS 2024 (abstract): https://www.ndss-symposium.org/ndss-paper/flow-correlation-attacks-on-tor-onion-service-sessions-with-sliding-subset-sum/
- RECTor (summary only): https://arxiv.org/abs/2512.00436
- Martiny et al., NDSS 2021 (abstract): https://www.ndss-symposium.org/ndss-paper/improving-signals-sealed-sender/
- Careless Whisper v4: https://arxiv.org/html/2411.11194v4
- DCUtR study, IMC '26 (abstract): https://probelab.io/publications/large-scale-measurement-of-nat-traversal-for-the-decentralized-web-a-case-study-of-dcutr-in-ipfs/
- Oblivious Signaling, USENIX Security '26 (abstract): https://www.usenix.org/node/320762
- Withdrawn, do not use: https://arxiv.org/abs/2602.23560

**Mixnets**
- Nym docs: https://nym.com/docs/developers/rust , https://nym.com/docs/developers/what-is-a-nym-client , https://nym.com/docs/network/cryptography/zk-nym/zk-nym-overview (read through https://nym.com/docs/llms-full.txt)
- Nym roadmap 2026: https://nym.com/blog/nym-roadmap-2026 ; operator changelog: https://nym.com/docs/operators/changelog
- Nym API: https://validator.nymtech.net/api/v1/nym-nodes/rewarded-set
- Katzenpost: https://github.com/katzenpost/katzenpost , https://katzenpost.network/docs/threat_model/ , https://status.namenlos.network
- HOPR: https://github.com/hoprnet/hoprnet

**Overlays and P2P**
- iroh: https://docs.iroh.computer/concepts/security-privacy , https://docs.iroh.computer/transports/tor , https://docs.rs/iroh/1.7.0/iroh/endpoint/struct.Builder.html
- Yggdrasil FAQ: https://yggdrasil-network.github.io/faq.html
- Veilid changelog: https://gitlab.com/veilid/veilid/-/blob/main/CHANGELOG.md
- Session Router: https://github.com/session-foundation/session-router
- I2P incident: https://krebsonsecurity.com/2026/02/kimwolf-botnet-swamps-anonymity-network-i2p/ ; emissary: https://github.com/eepnet/emissary

**Messengers**
- SimpleX: https://github.com/simplex-chat/simplexmq/blob/stable/protocol/security.md , https://github.com/simplex-chat/simplexmq/blob/stable/src/Simplex/Messaging/Client.hs , https://simplex.chat/docs/guide/privacy-security.html , https://simplex.chat/blog/20240604-simplex-chat-v5.8-private-message-routing-chat-themes.html , https://simplex.chat/blog/20261121-simplex-chat-security-audit-trail-of-bits-security-process.html
- Cwtch: https://docs.cwtch.im/security/components/cwtch/server , https://docs.cwtch.im/security/components/connectivity/intro
- Briar: https://briarproject.org/how-it-works/
- bitchat: https://github.com/permissionlesstech/bitchat

**Push, Android, tokens**
- Apple transparency report H2 2025: https://www.apple.com/legal/transparency/pdf/requests-2025-h2-en.pdf ; US guidelines: https://www.apple.com/legal/privacy/law-enforcement-guidelines-us.pdf
- Android Doze: https://developer.android.com/training/monitoring-device-state/doze-standby ; service types: https://developer.android.com/develop/background-work/services/fgs/service-types ; developer verification: https://developer.android.com/developer-verification
- UnifiedPush Android spec: https://unifiedpush.org/developers/spec/android/
- Privacy Pass: https://www.rfc-editor.org/rfc/rfc9576.html ; ARC draft: https://datatracker.ietf.org/doc/draft-ietf-privacypass-arc-protocol/

Package versions and repository dates were read from the crates.io and GitHub APIs on 2026-12-25.

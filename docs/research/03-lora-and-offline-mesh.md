# 03 - LoRa, offline mesh and delay-tolerant messaging

Status: research input for a decision. Sources were checked on 25 December 2026 unless noted.

Evidence labels:

- **[F]** fact: read in the linked source.
- **[S]** seen only in a search summary or a secondary report; the primary page was not read.
- **[C]** computed here; the method is shown.
- **[I]** inference or opinion of this document.

Confidence is given as high, medium or low where it matters.

## Key findings

1. **LoRa forces the message format, so decide it now.** A LoRa frame is at most 255 bytes. After mesh headers, about 233 bytes are left on Meshtastic and 184 on MeshCore. A standard MLS application message costs about 146 bytes before any text **[C]**. "One format everywhere" works only as **one message model with two encodings**: a full one, and a compact one that fits one frame. (High confidence)
2. **Recommended compact envelope: 176 bytes maximum in total, padded to 64, 112 or 176.** Fixed cost is 36 bytes, so the text limits are 28, 76 and 140 bytes. It has no sender ID, no per-message signature and no key exchange on air. **[I]**
3. **Airtime is the real limit.** A 100-byte text takes 1.13 s on Meshtastic LongFast. A whole neighbourhood sharing one flooding channel gets on the order of 80 messages per hour, not per person **[C/I]**. Plan for short text and acknowledgements only.
4. **Every existing mesh leaks metadata.** Meshtastic and MeshCore send stable identifiers in clear. Bitchat's own whitepaper calls metadata its weakest part ([source](https://raw.githubusercontent.com/permissionlesstech/bitchat/main/WHITEPAPER.md)). Treat their encryption as absent and use only ours.
5. **LoRa is dangerous for activists facing a state.** Each transmission is a beacon, seconds long and audible for kilometres. It should be off by default, with receive-only as the first step. **[I]**
6. **Use existing hardware as a modem; do not write firmware first.** Meshtastic private-port tunnelling gives reach. MeshCore's KISS modem and RNode give a raw radio. Bitchat already ships this pattern for Meshtastic and RNode ([source](https://raw.githubusercontent.com/permissionlesstech/bitchat/main/docs/TRI-BAND-RADIO.md)).
7. **Do not link Reticulum.** Its licence has had field-of-use restrictions since April 2025. Its maintainer left public interaction in December 2025, though he still commits heavily.
8. **US rules are unsettled.** The common 250 kHz and 62.5 kHz defaults appear not to meet the 500 kHz minimum for digital modulation. The FCC has said nothing publicly.
9. **Order of work: carried files and LAN, then Bluetooth, then LoRa.** Carried bundles are the cheapest to build, need no radio, and test the delay-tolerant design. **[I]**
10. **Biggest uncertainty: real delivery and real danger.** No measured field study was found of phone-mesh delivery during a shutdown, and no documented case either way of LoRa users being located.

## 1. Existing systems

### 1.1 Overview

| System | Links | Encryption | Limits and scale | Status, late 2026 | Licence |
|---|---|---|---|---|---|
| [Meshtastic](https://github.com/meshtastic/firmware) | LoRa; phone over BLE/USB/TCP | Channels: AES-CTR with shared key. DMs: X25519 + AES-CCM since 2.5 | Max 7 hops; 233 B data | Stable 2.7.26 (24 Jun 2026); 2.8.4 pre-release (24 Dec 2026) | GPL-3.0 |
| [MeshCore](https://github.com/meshcore-dev/MeshCore) | LoRa; companion over BLE/USB | AES-128-ECB, 2-byte MAC | Up to 64 hops; 184 B payload | v1.19.0 (3 Dec 2026), very active | Firmware MIT; official apps closed |
| [Reticulum](https://github.com/markqvist/Reticulum) (RNS) | LoRa via RNode, TCP, serial, others | X25519, Ed25519, AES-256-CBC + HMAC-SHA256, ratchets | MTU 500; up to 128 hops | 1.6.2 (2 Dec 2026) | Reticulum License (restricted) |
| [LXMF](https://github.com/markqvist/LXMF) | Runs on RNS | From RNS; Ed25519 signature | 111 B overhead per message | 1.3.2 (2 Dec 2026) | Reticulum License |
| [Sideband](https://github.com/markqvist/Sideband) | LXMF app | From LXMF | - | 2.3.2 (2 Dec 2026) | CC BY-NC-SA 4.0 |
| [Bitchat](https://github.com/permissionlesstech/bitchat) | BLE, Nostr over Tor, LoRa bridge | Noise XX; one-time prekeys for couriers | Max 7 BLE hops | iOS/macOS 2.2.3 (20 Dec 2026); Android 2.2.0 (28 Oct 2026) | Unlicense (iOS); MIT (Android, per repository metadata; its README says public domain) |
| [Briar](https://briarproject.org/news/2026-maintenance-mode/) | Bluetooth, Wi-Fi, Tor, memory cards | Own protocols, audited historically (not re-checked) | Direct contacts; no blind relaying | Maintenance mode since 9 Jul 2026 | GPL-3.0-or-later (from project knowledge; the file's opening is GPL text) |
| [Berty](https://github.com/berty/berty) | BLE, mDNS, IP | Wesh protocol | Not verified | 2.472.2 (16 Nov 2026); README still says not for sensitive data | Apache-2.0 OR MIT |
| goTenna Pro | Proprietary radio | See section 2 | - | Company [bought by Forterra](https://www.globenewswire.com/news-release/2025/10/09/3164289/0/en/forterra-acquires-gotenna-advancing-autonomous-mission-systems-with-next-generation-communication-technology.html) (9 Oct 2025); defence focus **[S]** | Proprietary |
| [disaster.radio](https://github.com/sudomesh/disaster-radio) | LoRa + Wi-Fi | None found | - | README: "not actively developed", seeks a maintainer | Not verified |
| [Serval DNA](https://github.com/servalproject/serval-dna) | Wi-Fi, mesh extender | Curve-based identities | - | Last commit 2 Jun 2022 | Not re-checked |

### 1.2 Meshtastic

- **Routing [F].** Managed flooding, with next-hop routing for direct messages since 2.6. Every packet has a clear 16-byte header with destination, sender, packet ID, flags, channel hash, next hop and relay ([mesh algorithm](https://meshtastic.org/docs/overview/mesh-algo/)).
- **Payload [F].** The protobuf constant [`DATA_PAYLOAD_LEN`](https://raw.githubusercontent.com/meshtastic/protobufs/master/meshtastic/mesh.proto) is 233 bytes. Public-key encryption takes another 12.
- **Encryption limits [F].** Channel traffic is not authenticated. Keys are trusted on first use. Length is visible ([limitations](https://meshtastic.org/docs/about/overview/encryption/limitations/)). The lack of forward secrecy follows from its static keys.
- **Scale [F].** The project suggests leaving LongFast above about 60 nodes, and reports a Bay Area mesh of over 150 nodes on MediumSlow ([blog](https://meshtastic.org/blog/why-your-mesh-should-switch-from-longfast/)). DEF CON 2025 had over 2,000 nodes with special firmware, and suffered large-scale identity spoofing ([blog](https://meshtastic.org/blog/that-one-time-at-defcon/)).
- **Conflicting evidence.** One [independent simulation](https://clemenssimon.github.io/MeshRoute/), not peer reviewed, gives 27-87% delivery up to 200 nodes and 3% at 500. The project [argues](https://meshtastic.org/blog/why-meshtastic-uses-managed-flood-routing/) that flooding suits broadcast better than routing does.
- **Version 2.8 [F].** Signed broadcasts, position and telemetry off by default, a new US default (LongTurbo) and narrow EU presets ([blog](https://meshtastic.org/blog/lets-talk-about-2-8/)). The blog says nodes sign. The 2.8.4 notes say nodes do not sign in the default Compatible mode. Test this rather than assume it.
- **Useful for us [F].** Pre-release [2.8.3](https://github.com/meshtastic/firmware/releases/tag/v2.8.3.65961e2) adds Transparent mode: the node is "a plain LoRa modem, with the client handling encryption and routing". API stability is unverified.

### 1.3 MeshCore

- **Routing [F].** Fixed repeaters relay. The first message floods, later ones follow a learned path ([packet format](https://raw.githubusercontent.com/meshcore-dev/MeshCore/main/docs/packet_format.md)). This uses less airtime but depends on repeaters someone placed in advance.
- **Weak cryptography [F].** AES-128 in ECB mode and an HMAC cut to 2 bytes ([payload format](https://raw.githubusercontent.com/meshcore-dev/MeshCore/main/docs/payloads.md), [constants](https://raw.githubusercontent.com/meshcore-dev/MeshCore/main/src/MeshCore.h)). A [third-party review from April 2026](https://people.debian.org/~winnie/meshcore/BugOverview.html) lists 23 findings, including unauthenticated crashes. Whether they are fixed was not verified.
- **Custom payloads are limited [F].** In current code, [`RAW_CUSTOM`](https://raw.githubusercontent.com/meshcore-dev/MeshCore/main/src/Mesh.cpp) packets are accepted only on direct routes. A comment says "don't flood route these (yet)". A MeshCore tunnel would therefore not get discovery flooding.
- **Governance [F].** The core team [split on 23 April 2026](https://blog.meshcore.io/2026/04/23/the-split) over a trademark filing; see [LWN](https://lwn.net/Articles/1070218/). The final outcome was not verified.
- **Closed parts [F].** Official mobile apps are closed source ([FAQ 5.7](https://raw.githubusercontent.com/meshcore-dev/MeshCore/main/docs/faq.md)).

### 1.4 Reticulum: licence and maintainer

**Licence [F, high confidence].**

- RNS was MIT. It changed on 15 April 2025, effective from release 0.9.4 (repository history).
- The current [licence](https://raw.githubusercontent.com/markqvist/Reticulum/master/LICENSE) is MIT text plus two conditions. The software must not be used in systems that include the ability to purposefully harm people. It must not be used, directly or indirectly, to create AI training datasets.
- LXMF uses the same licence. Sideband is [CC BY-NC-SA 4.0](https://raw.githubusercontent.com/markqvist/Sideband/main/LICENSE), which bars commercial use. RNode firmware is [GPLv3](https://github.com/markqvist/RNode_Firmware).
- **[I]** Field-of-use limits conflict with the Open Source Definition and with the GPL/AGPL ban on further restrictions. Linking RNS would restrict our licence choice and packaging. Get legal advice before any linking.

**The protocol [F].** The README says the protocol was dedicated to the public domain in 2016. There is no separate formal specification: the Python code is the reference. A [manual chapter](https://reticulum.network/manual/brandolinis.html) also claims that the modern wire format builds on restricted work and that machine-generated ports infringe. It accepts independent human implementations. These claims pull in different directions, and their legal force is untested as far as this research found.

**Maintainer [F].**

- [MIRROR.md](https://raw.githubusercontent.com/markqvist/Reticulum/master/MIRROR.md), committed on 28 December 2025, says Mark Qvist is stepping back from all public-facing interaction. GitHub is only a mirror, with no support or discussion there.
- Development did not stop. Repository history shows over 1,000 commits by him in 2026, including 357 in May and 130 in November.
- **[I]** It is active, but depends on one person who does not take public reports in the usual way.

**Rust ports.**

| Port | Version | Licence | Note |
|---|---|---|---|
| [Beechat Reticulum-rs](https://github.com/BeechatNetworkSystemsLtd/Reticulum-rs) | 0.1.0 | MIT | Active; has Python interoperability tests |
| [FreeTAKTeam LXMF-rs](https://github.com/FreeTAKTeam/LXMF-rs) | 0.20.0 (23 Dec 2026) | EPL-2.0 OR GPL-2.0-or-later | Very active |
| [rns-rs](https://github.com/lelloman/rns-rs) | rns-core 0.12.0 (25 Dec 2026) | Non-standard | Very active |

The upstream README recognises [microReticulum](https://github.com/attermann/microReticulum) (C++) and Reticulum-Go, and no Rust port. None of these was audited here.

**Worth copying [F].** Packets carry no source address. Link setup takes 3 packets and 297 bytes ([manual](https://reticulum.network/manual/understanding.html)). LXMF supports store-and-forward nodes and paper messages. Releases 1.6.1 and 1.6.2 added proof-of-work stamps on announcements against flooding.

### 1.5 Bitchat: the closest prior art

- **Courier delivery [F].** Contacts carry sealed envelopes addressed by a daily-changing 16-byte tag. Limits are 16 KiB and 24 hours, with a small copy budget and separate quotas for strangers.
- **LoRa bridge [F].** It attaches to a Meshtastic or RNode device over BLE. It splits messages into at most 12 chunks and caps private messages at 768 bytes. It refuses voice, files, sync, announcements and prekeys. It limits LongFast to 6 frames per minute ([design](https://raw.githubusercontent.com/permissionlesstech/bitchat/main/docs/TRI-BAND-RADIO.md)).
- **Known weakness [F].** The 8-byte peer ID never changes. Announcements publish static keys, nicknames and neighbours in clear ([whitepaper](https://raw.githubusercontent.com/permissionlesstech/bitchat/main/WHITEPAPER.md)).
- No independent 2026 audit was found.

### 1.6 Briar: the cautionary tale

Briar has the most careful threat model here, yet it moved to maintenance mode. It cites lack of funding, battery use, unreliable Android background work, hard contact adding and missing features ([announcement](https://briarproject.org/news/2026-maintenance-mode/)). **[I]** Security was not the failure. Background reliability, onboarding and money were.

### 1.7 UMSH: a design reference

[UMSH](https://github.com/darconeous/umsh) is an experimental Rust LoRa protocol under MIT/Apache. It uses AES-SIV, 4-16 byte authentication tags, hidden sender and recipient, and optional forward secrecy. Its author states that it depended on LLM coding assistance. Read its specification and tests; do not depend on it yet.

## 2. Security failures and lessons

| Failure | What happened | Lesson for us |
|---|---|---|
| [Meshtastic CVE-2025-52464](https://github.com/meshtastic/firmware/security/advisories/GHSA-gq7v-jr8c-mfr7) | Vendors cloned firmware images, so devices shared key pairs; some had weak randomness. Fixed in 2.6.11 | Generate keys in the app, never in radio firmware. Detect duplicate keys |
| [Meshtastic CVE-2025-53627](https://github.com/meshtastic/firmware/security/advisories/GHSA-377p-prwp-4hwf) | Forged DMs using the shared channel key were shown as encrypted. Fixed in 2.7.15 | No silent downgrade. The interface shows only verified state |
| [Meshtastic CVE-2025-55292](https://github.com/meshtastic/firmware/security/advisories/GHSA-45vg-3f35-7ch2) | A spoofed "ham mode" flag downgraded a victim's encryption | Identity is the key, not a node number. Unsigned flags change nothing |
| [Meshtastic GHSA-95pq-gj5v-4fg2](https://github.com/meshtastic/firmware/security/advisories/GHSA-95pq-gj5v-4fg2) | A stored key could be cleared and replaced. Fixed in 2.6.3 | Key changes need explicit approval |
| [Meshtastic GHSA-7ph5-2mjv-69h8](https://github.com/meshtastic/firmware/security/advisories/GHSA-7ph5-2mjv-69h8) | One badly encoded name broke iOS management across a mesh | Bounded parsers, fuzzing, fail per message |
| [Bitchat 2025](https://blog.trailofbits.com/2025/07/18/building-secure-messaging-is-hard-a-nuanced-take-on-the-bitchat-security-debate/) | Contacts could be impersonated because identity was not bound to keys | Bind identity to the handshake. Get a review before promising safety |
| [goTenna Pro](https://www.cisa.gov/news-events/ics-advisories/icsa-24-270-04) | Unauthenticated keys, encryption without integrity, clear callsigns, weak randomness, visible length | Authenticate everything, use AEAD, pad, use the system RNG |
| [Bridgefy](https://eprint.iacr.org/2021/214) | Users tracked, messages forged and read; one message could stop the network | A mesh marketed to protesters gets attacked. Test decompression and parser abuse |
| MeshCore review (section 1.3) | ECB mode, 2-byte MAC | Never shorten the tag below 8 bytes; use 16 by default |

**Common pattern [I].** Most failures were in identity binding, downgrade handling or parsing, not in ciphers.

## 3. LoRa numbers

### 3.1 Payload limits

- **Raw LoRa:** 255 bytes per frame ([RNode constant citing the Semtech datasheet](https://raw.githubusercontent.com/markqvist/RNode_Firmware/master/Config.h)). Raw meshes may use this at every spreading factor (SF).
- **LoRaWAN limits are lower.** They are network rules, not modem limits, but they show what is sensible.

| LoRaWAN region | SF12 | SF11 | SF10 | SF9 | SF8 | SF7 |
|---|---|---|---|---|---|---|
| [EU868](https://www.thethingsnetwork.org/docs/lorawan/regional-parameters/eu868/), 125 kHz | 51 | 51 | 51 | 115 | 222 | 222 |
| [US915](https://www.thethingsnetwork.org/docs/lorawan/regional-parameters/us915/), uplink, 125 kHz | - | - | 11 | 53 | 125 | 222 |

(Application bytes, repeater-compatible tables. The data-rate to SF mapping is the standard one.)

### 3.2 How airtime was computed

Standard Semtech formula, explicit header, CRC on:

```
Tsym     = 2^SF / BW
DE       = 1 if Tsym > 16 ms, else 0
Nsym     = 8 + max(ceil((8*PL - 4*SF + 28 + 16) / (4*(SF - 2*DE))) * CRdenominator, 0)
airtime  = (preamble + 4.25 + Nsym) * Tsym
```

- PL is all bytes on air, including the mesh header. CRdenominator is 5 for 4/5 and 8 for 4/8.
- Preamble: 16 symbols for [Meshtastic](https://meshtastic.org/docs/overview/mesh-algo/), 32 for [MeshCore at SF8 and below](https://raw.githubusercontent.com/meshcore-dev/MeshCore/main/src/helpers/radiolib/RadioLibWrappers.h), 8 for the generic rows.

**Worked example.** A 100-byte text on LongFast (SF11, 250 kHz, CR 4/5) with a 16-byte header:

- Tsym = 2048 / 250000 = 8.192 ms, so DE = 0. PL = 116.
- ceil((928 - 44 + 44) / 44) = 22. Nsym = 8 + 22 x 5 = 118.
- (16 + 4.25 + 118) x 8.192 ms = **1,133 ms**.

**Cross-check.** The same script gives 1,974.272 ms for 38 bytes at SF12/125 kHz and 82.176 ms at SF7/125 kHz. Both equal the test values in [lora-modulation](https://raw.githubusercontent.com/lora-rs/lora-rs/main/lora-modulation/src/lib.rs).

### 3.3 Airtime per transmission [C]

Meshtastic rows include its 16-byte header, but not a few bytes of protobuf. Other rows count only the stated bytes.

| Preset | SF / kHz / CR | 50 B | 100 B | 200 B |
|---|---|---|---|---|
| Meshtastic ShortFast | 7 / 250 / 4-5 | 66 ms | 102 ms | 176 ms |
| Meshtastic MediumFast | 9 / 250 / 4-5 | 211 ms | 324 ms | 560 ms |
| Meshtastic LongFast | 11 / 250 / 4-5 | 723 ms | 1,133 ms | 1,870 ms |
| Meshtastic LongTurbo | 11 / 500 / 4-8 | 509 ms | 837 ms | 1,426 ms |
| Meshtastic LongModerate | 11 / 125 / 4-8 | 2,429 ms | 3,871 ms | 6,754 ms |
| MeshCore US recommended | 7 / 62.5 / 4-5 | 244 ms | 398 ms | 685 ms |
| MeshCore EU default, CR 4/5 assumed | 8 / 62.5 | 447 ms | 714 ms | 1,226 ms |
| Generic SF7 / SF9 / SF12 | 125 / 4-5 | 98 / 329 / 2,302 ms | 174 / 554 / 3,940 ms | 318 / 1,005 / 7,217 ms |

Preset sources: [Meshtastic](https://meshtastic.org/docs/overview/radio-settings/), MeshCore [defaults](https://raw.githubusercontent.com/meshcore-dev/MeshCore/main/platformio.ini) and [FAQ](https://raw.githubusercontent.com/meshcore-dev/MeshCore/main/docs/faq.md).

### 3.4 Capacity [C, then I]

**Per transmitter.** Legal maximum of 100-byte messages per hour, plus 16-byte header:

| Preset | 10% duty | 1% duty |
|---|---|---|
| LongFast | 318 | 32 |
| MediumFast | 1,111 | 111 |
| SF12/125, 8-symbol preamble | about 80 | about 8 |

**Per neighbourhood.** The shared channel fills first. Assume LongFast at 25% busy, a practical ceiling chosen here, not a sourced one:

- 0.25 x 3,600 s / 1.133 s = about 795 transmissions per hour.
- If each message is sent once and repeated by 9 audible relays, that is about **80 messages per hour for everyone in range**.
- Acknowledgements, retries and telemetry reduce it further.

**Large objects.** A 100 KiB photo at 180 bytes per frame needs 569 frames. On LongFast that is about 16 minutes of pure airtime, or 2.7 hours at 10% duty, for one hop with no loss. LoRa media is not viable.

### 3.5 Range

| Evidence | Result |
|---|---|
| [Zurich field trial](https://arxiv.org/abs/2509.22568), 868 MHz LongFast, up to 10 nodes | 1.2 km urban, 92% delivery |
| [One urban MeshCore user](https://hackaday.com/2025/12/06/lessons-learned-after-trying-meshcore-for-off-grid-text-messaging) | About 5 city blocks at most |
| [Meshtastic ground records](https://meshtastic.org/docs/overview/range-tests/) | Over 331 km between high points |

**[I]** Plan for 0.5-2 km between street-level handhelds in cities. Tens of kilometres need height and line of sight. Records say nothing about street use.

## 4. Law

This is not legal advice.

### 4.1 Licence-free bands

**Europe [F].** [ERC/REC 70-03](https://docdb.cept.org/document/845), last amended 9 October 2026, lists these limits. National rules vary.

| Band (MHz) | Power (e.r.p.) | Duty cycle over 1 hour |
|---|---|---|
| 433.05-434.79 | 10 mW | 10% |
| 865-868 | 25 mW | 1% |
| 868.0-868.6 | 25 mW | 1% |
| 868.7-869.2 | 25 mW | 0.1% |
| **869.4-869.65** | **500 mW** | **10%** |
| 869.7-870 | 5 mW, or 25 mW | none, or 1% |

Several entries also allow listen-before-talk with frequency agility instead of a duty cycle.

**United States [F].** [47 CFR 15.247](https://www.ecfr.gov/current/title-47/section-15.247) has no duty-cycle limit. Digital modulation needs at least **500 kHz** of 6 dB bandwidth, at up to 1 W with a 6 dBi antenna. Narrower signals need real frequency hopping over at least 25 or 50 channels. Otherwise [15.249](https://www.ecfr.gov/current/title-47/section-15.249) allows only 50 mV/m at 3 m, about -1.2 dBm EIRP **[C]**.

**The 2026 US problem [F].**

- A [MeshCore issue](https://github.com/meshcore-dev/MeshCore/issues/945) and [Hackaday](https://hackaday.com/2026/09/17/fcc-ism-rules-may-shatter-lora-mesh-communities/) report that the usual 62.5 kHz and 250 kHz defaults appear non-compliant. The FCC has made no public statement.
- Meshtastic 2.8 moved its US default to 500 kHz. A Philadelphia group found that 500 kHz suffered more from city interference, and moved to MeshCore at 500 kHz.
- **[I]** Ship only 500 kHz US presets. Expect them not to match every local mesh.
- NextNav's request to reorganise 902-928 MHz (WT Docket 24-240) appears to be still pending **[S]**.

### 4.2 Encryption

- **Amateur bands [F].** US rules ban ["messages encoded for the purpose of obscuring their meaning"](https://www.ecfr.gov/current/title-47/section-97.113). The FCC [dismissed a petition](https://www.arrl.org/news/fcc-dismisses-encryption-petition) to relax this. ITU rules set a similar limit for international amateur contacts **[S]**. Other national rules were not checked.
- **Licence-free bands.** No encryption ban was seen in the US or European rules read here. National cryptography or import laws may still apply.
- **[I]** Never offer an amateur-radio transport or "ham mode" for private messages.

## 5. Radio exposure

**What an observer gets.**

| Signal | Exposed |
|---|---|
| Any transmission | Time, length, approximate position, and that someone is using a mesh |
| Meshtastic | Stable sender and destination numbers, hop data, channel hash |
| MeshCore | Short node hashes. Adverts carry the public key and optional name and position |
| Bitchat BLE | A permanent peer ID, static keys, nickname and neighbours, within Bluetooth range |

**How hard is it?**

- **Decoding is routine [S].** Free desktop, browser and phone software now decodes Meshtastic from cheap receivers ([examples](https://www.rtl-sdr.com/tag/meshtastic/)).
- **Direction finding is a hobby activity [F].** [KrakenSDR](https://github.com/krakenrf/krakensdr_docs/wiki/03.-Direction-Finding-Background-Theory) gives bearings with off-the-shelf parts. Reflections cause errors, so several readings are needed.
- **Accuracy varies.** One 2026 study located a low-power transmitter [within 10 m in line of sight](https://arxiv.org/abs/2606.04756), using a different waveform from LoRa. LoRaWAN fingerprinting gave errors of [214-689 m](https://arxiv.org/pdf/1908.05085) **[S]**.
- **Changing IDs is not enough.** Lab studies tell individual LoRa radios apart by hardware imperfections, with reported accuracy above 90% for sets of 20-25 devices ([survey](https://pmc.ncbi.nlm.nih.gov/articles/PMC11244599)) **[S]**. Field accuracy degrades with drift, noise and changed deployment.

**How dangerous is it? [I, medium confidence]**

| Situation | Risk |
|---|---|
| Disaster, hiking, community use | Low |
| Protest against local police with no radio unit | Medium: identifiers and repeated use build a pattern |
| State with signals intelligence, or a war zone | **High: assume every transmission can be located.** Do not transmit from home or a safe house |
| Countries where radios are illegal or suspicious | High from possession alone |

No documented case was found of an activist located through a LoRa mesh. That is missing evidence, not safety.

**Mitigations [I].** Receive-only mode, no beacons or automatic replies, batching, rotating tags, fixed lengths, lowest workable power, and moving between transmissions. A relay placed away from people helps. None of these hides the transmission itself.

**Research reference [F].** A [2022 paper](https://arxiv.org/abs/2207.04145) shows that a phone mesh can hide metadata by sending everything to everyone. In simulation it handled 200 users each sending every 30 seconds, or over 3,000 at one per minute. That fits Bluetooth crowds, not LoRa airtime.

## 6. Integration path

### 6.1 Options

| Path | For | Against | Verdict |
|---|---|---|---|
| Tunnel through Meshtastic ([port 256 or above](https://raw.githubusercontent.com/meshtastic/protobufs/master/meshtastic/portnums.proto)) | Largest installed base; relays carry unknown ports by design (test this) | Clear fixed sender ID; shared congestion | **First** |
| [MeshCore KISS modem](https://raw.githubusercontent.com/meshcore-dev/MeshCore/main/docs/kiss_modem_protocol.md) | Raw packets up to 255 B; no forced crypto or ID; MIT | Needs reflashing; no existing mesh relays | **Second** |
| [RNode](https://github.com/markqvist/RNode_Firmware) over KISS | Mature raw modem; no Reticulum needed | GPLv3 firmware, separate device | Same adapter as above |
| Meshtastic Transparent mode | Raw modem on popular hardware | Pre-release | Watch |
| MeshCore companion / `RAW_CUSTOM` | Repeaters save airtime | Direct routes only; 184 B | Later |
| Reticulum daemon | Multi-hop over many links | Licence, one maintainer | Optional external bridge only |
| Own firmware | Full control: rotating IDs, no fixed header | Certification, boards, updates, support burden | Only after measurements |

A raw modem has no multi-hop. We would then supply our own simple relaying. **[I]**

**Licence note [I].** The Rust `meshtastic` crate is GPL-3.0. Speaking a documented serial/BLE protocol to a separate device is different from linking that crate. The [meshcore-rs](https://github.com/andrewdavidmackenzie/meshcore-rs) crate is MIT. Settle our licence before choosing.

### 6.2 Rust ecosystem

| Crate | State (December 2026) | Use |
|---|---|---|
| [lora-phy](https://github.com/lora-rs/lora-rs) | Release 3.0.1 is from July 2024; the repository is very active | Firmware only; pin a git revision |
| [lora-modulation](https://crates.io/crates/lora-modulation) | 0.1.5 | **Use for airtime in the app** |
| [embassy](https://crates.io/crates/embassy-executor) / [esp-hal](https://crates.io/crates/esp-hal) | 0.10.0 / 1.3.0; active | Firmware, later |
| [meshtastic](https://crates.io/crates/meshtastic) | 0.1.9; GPL-3.0 | Reference or optional helper process |
| [btleplug](https://github.com/deviceplug/btleplug) | 0.13.7; central role only; Windows, macOS, Linux, iOS, Android | **Connect to radios** |
| [blew](https://github.com/mcginty/blew) | 0.6.2; central and peripheral; no Windows; AGPL-3.0-or-later; experimental | Candidate for phone-to-phone |
| [raptorq](https://crates.io/crates/raptorq) / [reed-solomon-simd](https://crates.io/crates/reed-solomon-simd) | 2.0.2 / 3.1.0 | Large / small erasure coding |
| [negentropy](https://crates.io/crates/negentropy) | 0.5.3 (Nov 2026) | Sync on fast links |
| [minisketch-rs](https://crates.io/crates/minisketch-rs) | 0.1.9 from 2020; the C++ library is maintained | Wrap C++ or write a small binding |
| [minicbor](https://crates.io/crates/minicbor) | 2.3.1 | Message content encoding |

## 7. Bluetooth and Wi-Fi

### 7.1 Android

- BLE needs [runtime permissions](https://developer.android.com/develop/connectivity/bluetooth/bt-permissions) to scan, advertise and connect.
- Background work needs a live process: typically a `connectedDevice` foreground service with a visible notification. A scan can also wake the app ([guide](https://developer.android.com/develop/connectivity/bluetooth/ble/background)). Some vendors still stop such services.
- **New in Android 17 [F].** Apps targeting SDK 37 need [`ACCESS_LOCAL_NETWORK`](https://developer.android.com/privacy-and-security/local-network-permission) for mDNS and all LAN sockets. It is blocked by default. It shares a permission group with Bluetooth.
- [Wi-Fi Aware](https://developer.android.com/develop/connectivity/wifi/wifi-aware) is optional hardware, and may be unavailable during tethering or Wi-Fi Direct use.

### 7.2 macOS and interoperability

- Apple's [WiFiAware framework](https://developer.apple.com/documentation/wifiaware) lists iOS, iPadOS and Mac Catalyst 26. It does not list native macOS. Whether Catalyst works on real Macs was not tested.
- Apple's older peer-to-peer Wi-Fi (AWDL) is proprietary and does not reach Android.
- BLE [advertising](https://developer.apple.com/documentation/corebluetooth/cbperipheralmanager/startadvertising(_:)) allows only a name and service UUIDs, about 28 bytes. Put no user data there.
- Behaviour while a Mac sleeps was not verified. Assume no relaying.

### 7.3 What works across platforms [I]

| Pair | Discovery | Data |
|---|---|---|
| Android - Android | BLE | BLE, then Wi-Fi Aware if available |
| Android - macOS | BLE | BLE L2CAP or GATT; same LAN or hotspot for bulk |
| macOS - macOS | BLE or mDNS | LAN |
| Windows | btleplug as central only | LAN; peripheral role needs own code |

BLE is the common link and needs our own small peripheral layer in Kotlin, Swift or WinRT behind one Rust trait. Reserve Wi-Fi Aware for Android bulk transfer. Rotate advertised IDs together with the Bluetooth address, or the rotation is useless.

## 8. Message formats and delivery

### 8.1 Encoding

| Option | Assessment |
|---|---|
| Fixed binary layout | **Outer envelope.** Smallest, easy to bound and fuzz |
| Deterministic CBOR, integer keys | **Inner content.** Extensible and compact |
| COSE | Good registry and reviewed structures, but its headers repeat what context already fixes. Use on fast links only if interoperability needs it |
| Protobuf | Fine for talking to Meshtastic. No canonical encoding, so avoid it under hashes and signatures |
| [MLS PrivateMessage](https://www.rfc-editor.org/rfc/rfc9420) | Full profile only; see below |
| [Bundle Protocol 7](https://www.rfc-editor.org/rfc/rfc9171) | Copy its ideas, not its bytes |

**MLS overhead [C].** With a 16-byte group ID, Ed25519 and a 16-byte tag:

```
version+wire format 4 | group ID 17 | epoch 8 | type 1 | auth data 1
encrypted sender data 29 | ciphertext length 2
inner: text length 1-2 + signature 66 + tag 16
total: 145-146 bytes
```

That leaves about 87 bytes in a Meshtastic frame and 38 on MeshCore. Commits and Welcome messages do not fit.

**Post-quantum keys [C].** ML-KEM-768 needs 1,184 + 1,088 = 2,272 bytes, or 13 frames: about 22 s of LongFast airtime with no loss. Signal's [SPQR](https://signal.org/blog/spqr/) spreads such keys across messages in erasure-coded chunks. Do this over fast links before radio use.

**Bundle Protocol [C].** A minimal bundle with short numeric addresses costs roughly 50 bytes, and exposes source and destination. Its useful ideas are an immutable header, creation time, lifetime, and payloads that relays cannot read.

### 8.2 Fragmentation and coding

- **LoRa:** one frame by default. Allow up to 4, with one parity frame for 3-4 fragments. If each frame arrives 80% of the time, four of four arrive 41% of the time. Any four of five arrive 74% **[C]**.
- **Each fragment must be cheap to reject.** Cap reassembly memory per peer and expire it.
- **Bulk:** [RaptorQ](https://github.com/cberner/raptorq) for BLE broadcast, USB, QR sequences and lossy Wi-Fi. It recovers K blocks from slightly more than K packets with high probability. Encrypt and hash the whole object first.

### 8.3 Synchronisation

| Link | Method |
|---|---|
| LoRa | Between known peers only: [Minisketch](https://github.com/bitcoin-core/minisketch). Ten missing 32-bit IDs cost 40 bytes |
| BLE, LAN, USB | [Range-based reconciliation](https://arxiv.org/abs/2212.13567) with full IDs. It needs several rounds, so it is unsuitable for LoRa |
| One-way media | Send everything still valid; the receiver removes duplicates |

### 8.4 Store, carry, forward

- Relays hold opaque envelopes until expiry, with a size cap and a copy budget (Bitchat's limits are a sane start).
- No global delivery promise. Show "handed to a carrier", "sent by radio" and "confirmed" as different states.
- Expired and duplicate messages must be harmless.
- Forward secrecy conflicts with long delay. Decide how long skipped-message keys live. One week is a starting point **[I]**.

### 8.5 Spam limits

No identity server exists, so combine limits:

1. Contacts first. Unknown senders get a small separate quota.
2. An airtime budget per device and per message class, below the legal limit.
3. Hop and lifetime caps set by the relay, not only by the sender.
4. Proof of work for unsolicited first contact. Reticulum is testing this. It costs phones more than attackers, so keep it secondary.
5. Never relay on LoRa for strangers by default.

These limit accidents and cheap abuse. A jammer or a well-funded flooder still wins.

## 9. What worked in practice

| Event | Evidence | Reading |
|---|---|---|
| India, July 2026 | [Interviews](https://pulse.internetsociety.org/en/blog/cost-of-access-when-the-internet-goes-dark-people-become-the-network/) report short messages and photos over Bitchat, Bridgefy and Briar in a 1.5 km shutdown zone, "useful only when enough people are physically present" | Best evidence found. Dense crowds help |
| India, blocking | GitHub was ordered to block repositories [within 3 hours](https://restofworld.org/2026/india-github-geoblock-jack-dorsey-bitchat/); store removal followed **[S]** | Distribution is the weak point |
| Uganda and Iran, January 2026 | [Download and usage jumps](https://www.al-monitor.com/originals/2026/01/ugandans-iranians-turn-dorseys-messaging-app-bitchat-web-crackdowns). LoRa hardware was reportedly [almost impossible to import](https://forklog.com/en/you-cant-block-them-all) into Uganda | Downloads are not deliveries. Radios must arrive earlier |
| Iran | EFF's [May 2026 guide](https://www.eff.org/deeplinks/2026/05/hackers-guide-circumventing-internet-shutdowns) reports some Bitchat success, and strong regard for Delta Chat on tiny amounts of remaining connectivity | Thin internet often matters more than mesh |
| Hong Kong, 2019-20 | Bridgefy was used, then [broken by researchers](https://eprint.iacr.org/2021/214) | Popularity in protests is not safety |
| Hurricane Helene, 2024 | Amateur radio and satellite documented ([ARRL](https://www.arrl.org/news/ham-radio-serving-southeast-us-recovery-efforts)) **[S]**; no solid Meshtastic evidence found | Trained operators and satellite did the work |
| Hurricane Melissa, Jamaica, 2025 | Bitchat [topped app charts](https://decrypt.co/346748/bitchat-tops-jamaica-app-charts-hurricane-melissa-cuts-connectivity); documented recovery used [Starlink](https://jis.gov.jm/usf-deploying-starlink-satellite-to-western-communities/) **[S]** | Same gap between downloads and proven use |

A November 2026 [paper on routing at protests](https://arxiv.org/abs/2611.10708) says earlier schemes have long delays or low delivery.

**Conclusions [I].**

- The app must be installed, with contacts verified, before the shutdown.
- Phone-to-phone sharing of the app and reproducible builds are resilience features, not extras.
- Using a sliver of internet well will probably help more people than LoRa.

## 10. RECOMMENDATION

All of this section is inference from the evidence above.

### 10.1 Message model

One logical message with one ID, in two encodings:

- **Full profile:** internet, LAN, BLE, files. Uses the main encryption protocol, signatures, attachments and post-quantum keys.
- **Compact profile:** LoRa, QR text, very thin links. Uses keys exported from an existing full session.

The app translates at the endpoints. Relays never convert, because they cannot decrypt. A sender may emit both encodings with the same inner message ID, and the receiver keeps one.

### 10.2 Byte budget

| Field | Bytes | Visible? |
|---|---|---|
| Version, type and size class | 1 | Yes |
| Routing tag, single-use | 8 | Yes, looks random |
| Expiry (coarse) and priority | 2 | Yes |
| Hop limit, changeable by relays | 1 | Yes, outside authentication |
| Authentication tag | 16 | Yes |
| **Outer total** | **28** | |
| Time | 4 | Encrypted |
| Content type and flags | 1 | Encrypted |
| Acknowledgement of earlier message | 2 | Encrypted |
| Text length | 1 | Encrypted |
| **Fixed total** | **36** | |

| Size class | Text | LongFast airtime | LongTurbo airtime |
|---|---|---|---|
| 64 B | 28 B | 0.89 s | 0.64 s |
| 112 B | 76 B | 1.26 s | 0.94 s |
| **176 B** | **140 B** | 1.71 s | 1.30 s |

(Airtime includes about 22 bytes of Meshtastic header and protobuf.) 176 leaves 8 bytes for an adapter header inside MeshCore's 184. In Cyrillic, Arabic or Persian, 140 bytes is about 70 characters.

**Rules to fix now:**

1. **No stable sender or recipient ID outside encryption.** The tag comes from the session key and message number. The receiver precomputes a window of expected tags. This also removes the need for a visible nonce. A daily tag, as in Bitchat, is simpler but links a day's messages.
2. **Recovery after long loss** needs a defined resynchronisation step.
3. **One-to-one messages carry no signature.** A shared-key tag is enough.
4. **Small groups** use a shared radio key. Any member can then forge another member. A 64-byte signature fixes that but cuts text to 76 bytes. Show the weaker state, or require the signature.
5. **The message ID is not on air.** Relays remove duplicates by routing tag.
6. **Relays never see plaintext size,** only the size class.
7. **Unknown versions are dropped,** never downgraded.
8. **Published test vectors and fuzz targets** come before the first release.

The tag and nonce scheme is a new cryptographic design. It needs expert review and must agree with `01-encryption.md`.

### 10.3 Integration order

| Step | Work | Exit test |
|---|---|---|
| 0 | Envelope codec, vectors, fuzzing, simulator with loss, delay and duplicates | Same message survives every simulated link |
| 1 | Encrypted bundles by file, USB, QR; LAN sync | Two offline devices converge by USB stick |
| 2 | BLE between Android, macOS and Linux | Measured delivery with 10+ phones, screens off |
| 3 | LoRa by Meshtastic tunnel, one-to-one text | Airtime governor holds the legal limit on real devices |
| 4 | Raw modem adapter (MeshCore KISS and RNode) | No fixed identifier found in a radio capture |
| 5 | Wi-Fi Aware on Android; optional Reticulum bridge process | Needs evidence of demand |
| 6 | Own Rust firmware | Only if step 4 shows a clear safety or reliability gain |

LoRa fits the bridge plugin layer: it needs serial or BLE access and no message keys.

### 10.4 Exclude over LoRa

- Images, video, voice, files, avatars, link previews.
- Key exchange, group membership changes, prekeys, post-quantum keys.
- Typing, presence and automatic read receipts.
- History sync, public rooms, groups above roughly 10-20 members.
- Location, unless the user sends it on purpose.
- Automatic beacons, and transmission without an explicit user choice.
- Any amateur-band use.

A delivery acknowledgement is allowed if the user enables it, since it makes the recipient transmit.

### 10.5 Alternatives considered

| Alternative | Choose it if |
|---|---|
| Adopt LXMF/Reticulum fully | Its licence is acceptable and joining that network matters more than control |
| Speak Bitchat's protocol | Reach on day one matters more than hiding identity; possible as a bridge |
| MLS everywhere, fragmented | Uniform group security outweighs two or more frames per text |
| No LoRa at all | Users mainly face capable states. BLE, carried files and thin internet still cover most needs |

### 10.6 Hardware to buy

Prices are rough and from secondary guides **[S]**; check before buying. Get the correct band (868 or 915 MHz).

| Item | Quantity | Purpose |
|---|---|---|
| [RAK4631](https://meshtastic.org/docs/hardware/devices/) WisBlock kit (nRF52840 + SX1262) | 2 | Reference board; later Rust firmware |
| Seeed Wio Tracker L1 (about $30) | 2 | Meshtastic and MeshCore handhelds |
| Heltec V3 or V4 (ESP32-S3 + SX1262, about $25-40) | 2 | Cheap second platform; both are [supported RNode boards](https://github.com/markqvist/RNode_Firmware) |
| Seeed T1000-E (about $45-60) | 1 | Realistic consumer device; uses an LR1110 radio |
| RTL-SDR receiver | 1 | Check what we really expose |
| Attenuators, dummy loads, shielded box | 1 set | Repeatable, legal multi-node tests |
| Android phones: Pixel, Samsung, Xiaomi | 3+ | Background limits; Wi-Fi Aware |
| Apple Silicon Mac | 1 | CoreBluetooth and sleep behaviour |

A KrakenSDR is useful later, to measure how easily our own test nodes are found.

### 10.7 Open questions

1. Is LoRa for disasters or for protests? The safe defaults differ.
2. Does the tag scheme survive long loss and several devices per user?
3. How should radio keys be derived from the main protocol, and when do they expire?
4. Is member-to-member forgery acceptable in radio groups?
5. Will Meshtastic nodes relay our private port reliably in busy meshes?
6. What will the FCC say about 250 kHz and 62.5 kHz use?
7. What BLE delivery do we get with locked phones from several vendors?
8. Which licence will the project use? This decides `blew`, `meshtastic` and RNS.

## 11. What could not be verified

- Fix status of the MeshCore review findings, and the trademark outcome.
- Any rigorous measurement of mesh delivery during a real shutdown.
- Any confirmed case, or credible denial, of LoRa users being located by authorities.
- Encryption rules for amateur radio outside the US; import or possession laws by country.
- Stability of Meshtastic 2.8 and Transparent mode, which are pre-release.
- Whether Reticulum's claims about ports would hold legally.
- Real macOS background behaviour, and Wi-Fi Aware through Mac Catalyst.
- Security of any Rust crate listed. Only activity and licence were checked.
- Several news items marked **[S]**, where the original page was blocked or not opened.

## 12. Sources

**Projects and code**
- Meshtastic: [firmware](https://github.com/meshtastic/firmware), [releases](https://github.com/meshtastic/firmware/releases), [advisories](https://github.com/meshtastic/firmware/security/advisories), [mesh algorithm](https://meshtastic.org/docs/overview/mesh-algo/), [radio settings](https://meshtastic.org/docs/overview/radio-settings/), [encryption limits](https://meshtastic.org/docs/about/overview/encryption/limitations/), [2.8](https://meshtastic.org/blog/lets-talk-about-2-8/)
- MeshCore: [repository](https://github.com/meshcore-dev/MeshCore), [packet format](https://raw.githubusercontent.com/meshcore-dev/MeshCore/main/docs/packet_format.md), [payloads](https://raw.githubusercontent.com/meshcore-dev/MeshCore/main/docs/payloads.md), [KISS modem](https://raw.githubusercontent.com/meshcore-dev/MeshCore/main/docs/kiss_modem_protocol.md), [review](https://people.debian.org/~winnie/meshcore/BugOverview.html), [LWN](https://lwn.net/Articles/1070218/)
- Reticulum: [repository](https://github.com/markqvist/Reticulum), [licence](https://raw.githubusercontent.com/markqvist/Reticulum/master/LICENSE), [MIRROR.md](https://raw.githubusercontent.com/markqvist/Reticulum/master/MIRROR.md), [manual](https://reticulum.network/manual/understanding.html), [licence chapter](https://reticulum.network/manual/brandolinis.html), [LXMF](https://github.com/markqvist/LXMF), [RNode](https://github.com/markqvist/RNode_Firmware)
- Bitchat: [whitepaper](https://raw.githubusercontent.com/permissionlesstech/bitchat/main/WHITEPAPER.md), [radio bridge](https://raw.githubusercontent.com/permissionlesstech/bitchat/main/docs/TRI-BAND-RADIO.md), [Android](https://github.com/permissionlesstech/bitchat-android)
- Others: [Briar](https://briarproject.org/news/2026-maintenance-mode/), [Berty](https://github.com/berty/berty), [disaster.radio](https://github.com/sudomesh/disaster-radio), [Serval](https://github.com/servalproject/serval-dna), [UMSH](https://github.com/darconeous/umsh)
- Rust: [lora-rs](https://github.com/lora-rs/lora-rs), [btleplug](https://github.com/deviceplug/btleplug), [blew](https://github.com/mcginty/blew), [raptorq](https://github.com/cberner/raptorq), [crates.io](https://crates.io)

**Security research**
- [Trail of Bits on Bitchat](https://blog.trailofbits.com/2025/07/18/building-secure-messaging-is-hard-a-nuanced-take-on-the-bitchat-security-debate/), [CISA on goTenna](https://www.cisa.gov/news-events/ics-advisories/icsa-24-270-04), [Breaking Bridgefy](https://eprint.iacr.org/2021/214), [Strong Anonymity for Mesh Messaging](https://arxiv.org/abs/2207.04145)

**Radio measurements**
- [Zurich trial](https://arxiv.org/abs/2509.22568), [LPWAN location](https://arxiv.org/abs/2606.04756), [LoRa fingerprinting survey](https://pmc.ncbi.nlm.nih.gov/articles/PMC11244599), [KrakenSDR](https://github.com/krakenrf/krakensdr_docs/wiki/03.-Direction-Finding-Background-Theory)

**Law**
- [ERC/REC 70-03](https://docdb.cept.org/document/845), [47 CFR 15.247](https://www.ecfr.gov/current/title-47/section-15.247), [47 CFR 15.249](https://www.ecfr.gov/current/title-47/section-15.249), [47 CFR 97.113](https://www.ecfr.gov/current/title-47/section-97.113), [ARRL on the petition](https://www.arrl.org/news/fcc-dismisses-encryption-petition), [Hackaday](https://hackaday.com/2026/09/17/fcc-ism-rules-may-shatter-lora-mesh-communities/)

**Standards and formats**
- [RFC 9420, MLS](https://www.rfc-editor.org/rfc/rfc9420), [RFC 9171, BPv7](https://www.rfc-editor.org/rfc/rfc9171), [Minisketch](https://github.com/bitcoin-core/minisketch), [range-based reconciliation](https://arxiv.org/abs/2212.13567), [Signal SPQR](https://signal.org/blog/spqr/)

**Platforms**
- [Android BLE background](https://developer.android.com/develop/connectivity/bluetooth/ble/background), [local network permission](https://developer.android.com/privacy-and-security/local-network-permission), [Wi-Fi Aware](https://developer.android.com/develop/connectivity/wifi/wifi-aware), [Apple WiFiAware](https://developer.apple.com/documentation/wifiaware)

**Field evidence**
- [Internet Society](https://pulse.internetsociety.org/en/blog/cost-of-access-when-the-internet-goes-dark-people-become-the-network/), [Rest of World](https://restofworld.org/2026/india-github-geoblock-jack-dorsey-bitchat/), [EFF](https://www.eff.org/deeplinks/2026/05/hackers-guide-circumventing-internet-shutdowns), [Al-Monitor](https://www.al-monitor.com/originals/2026/01/ugandans-iranians-turn-dorseys-messaging-app-bitchat-web-crackdowns), [protest routing paper](https://arxiv.org/abs/2611.10708)

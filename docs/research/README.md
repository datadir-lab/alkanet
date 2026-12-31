# Research index and synthesis

Date: 2026-12-25. Status: background research. Decisions and the proposed design are in
[the architecture spec](../specs/2026-12-25-architecture-design.md), which takes precedence.

Working assumption, not yet confirmed: surveillance resistance is the security baseline, and offline
and LoRa use is designed into the format from the start. No browser client for now.

## Documents

| File | Topic |
|---|---|
| [01-encryption.md](01-encryption.md) | 1:1 and group encryption, post-quantum, Rust libraries |
| [02-anonymity-transports.md](02-anonymity-transports.md) | Tor, mixnets, direct links, push, fallback policy |
| [03-lora-and-offline-mesh.md](03-lora-and-offline-mesh.md) | LoRa, Bluetooth, carried files, compact format |
| [04-prior-art.md](04-prior-art.md) | Existing messengers; build on, assemble or start over |
| [05-community-and-legal.md](05-community-and-legal.md) | User needs, trust, law, funding |
| [06-plugins-and-bridges.md](06-plugins-and-bridges.md) | Sandboxing, permissions, supply chain, bridges |
| [07-rust-engineering.md](07-rust-engineering.md) | xtask, testing, security checks, UI options |
| [08-repo-conventions.md](08-repo-conventions.md) | ADRs, rules, guardrails and hooks |
| [09-rune-and-dependencies.md](09-rune-and-dependencies.md) | Rune, dependency ownership, AGPL notes |
| [10-test-beds.md](10-test-beds.md) | How to test code written by agents |
| [11-multiple-devices.md](11-multiple-devices.md) | One account on several devices: linking, removal, recovery |
| [12-account-takeover.md](12-account-takeover.md) | How attackers get into messenger accounts |
| [13-first-contact.md](13-first-contact.md) | How people meet, false names, and what others learn |
| [14-familiar-features.md](14-familiar-features.md) | What people know from WhatsApp, and what of it costs protection |
| [15-curve-exposure.md](15-curve-exposure.md) | Where the elliptic-curve announcement of December 2026 would hit us, Tor and our dependencies |

Each report labels facts, inferences and unverified claims. Read those labels before relying on a
claim, especially ones that rest only on search excerpts.

## Where the reports agree

1. **Assemble, do not invent.** Use existing Rust components and design no new cryptographic
   primitives. New work belongs in spaces, roles, transports, plugins and transparency.
2. **Deterministic core.** Time, randomness, network and storage are inputs. This enables TDD,
   fuzzing and simulated partitions.
3. **Identity and membership code is the main danger.** Past failures were mostly there, not in
   ciphers.
4. **Fail closed.** Hold a message instead of silently using a weaker route.
5. **Relays are replaceable, and clients dial out.** New users should get several relays by default.
6. **Transports and bridges are different things.** Transports see ciphertext. Bridges usually end
   encryption.
7. **Reliability is a security feature.** People abandon tools that lose messages.

## Conflicts to resolve

| Question | Positions | How to decide |
|---|---|---|
| Group encryption | 01 prefers sender keys plus a signed membership graph. 04 says evaluate Marmot (MLS) first. | Partition test covering sender keys, Marmot and p2panda |
| LoRa overhead | 01 estimates about 25 bytes of encryption overhead per packet. 03 proposes 36 fixed bytes for the whole envelope. | Probably different scopes; write one byte-level layout and have it reviewed |
| UI | Decided: Rune. 07 did not evaluate it | Test keyboard, TalkBack and battery on real Android devices |
| Licence | Decided: AGPL-3.0-or-later | Plugin wording still open |

## Changes to the original idea

| Original | After research |
|---|---|
| Three plugin layers | Four types with separate runtimes: client, space, transport, bridge |
| All plugins shown to clients | Bots and bridges shown to everyone affected; client plugins shown only to their user |
| E2EE if needed | Always on for native chats; bridged chats carry a permanent label |
| Tor and mixnet as equals | Tor by default; mixnet experimental, on desktop, text only |
| Media everywhere | No media over LoRa |
| "Ungovernable" | Same technical goal, described publicly as having no central point of control |

## Risks to track

- **Elliptic curves.** Weaknesses in unnamed deployed cryptography were announced on 5 December
  2026. Use hybrid post-quantum encryption, plan post-quantum identities, and keep algorithms
  replaceable. Exposure of our code, Tor and other dependencies: [15-curve-exposure.md](15-curve-exposure.md).
- **LoRa can reveal location.** Keep transmission off by default. No measured evidence of delivery
  during a shutdown was found.
- **Developer liability** is unsettled.
- **Funding.** Several comparable projects are struggling.
- **App stores.** Google Play's position on downloaded WebAssembly is unclear.

## Suggested proof order

1. Partition test for group encryption, in simulation
2. Two command-line clients exchanging messages through one relay, then over Tor
3. The same message carried by file, then Bluetooth
4. Rune client on desktop and Android
5. LoRa through an existing device
6. Spaces and roles, then plugins, then one bridge

## Needs outside review

- Composite classical and post-quantum identity
- Sender-key and membership rules
- Radio envelope, including its routing tags and nonces
- Legal position of developers and relay operators

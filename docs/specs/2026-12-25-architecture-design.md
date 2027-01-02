# Architecture design

- **Status:** Draft for owner review; the core decisions are in ADR-0011 to ADR-0014
- **Date:** 2026-12-25
- **Name:** Alkanet, after the herb; crate names below are working names

Background and sources are in [`docs/research/`](../research/README.md). Points marked **Decided** come
from the owner. The rest is the proposed design.

## 1. Goal

A free, resilient messenger with no central point of control. It works over the internet, nearby links
and radio, and shows people who can see what. The core is a set of small Rust crates and an SDK that
others can build on. The project's own apps only consume them.

**Decided**

- Rust, AGPL-3.0-or-later, one repository, automation in `cargo xtask`
- Windows, macOS, Linux, Android and iOS, including older Android phones; no browser client for now
- UI built with Rune, pinned to one revision
- Small core assembled from existing parts, which gradually removes outside dependencies
- Audited cryptography is imported and owned, not rewritten
- Extensible enough to replace workplace chat, while the lean version carries none of that weight
- Built by a swarm of AI agents, test-first

**Not goals for the first releases:** voice and video calls, a browser client, a plugin
marketplace, tokens or payments.

## 2. Threat model

| Adversary | Protected | Not promised |
|---|---|---|
| Relay operator | Content, names, member lists; IP address in Private mode | Mailbox activity, timing, dropped messages |
| Internet provider or censor | Content and contacts; bridges help hide Tor use | Tor may be detected or blocked |
| Observer of the whole network | Content | Tor does not stop traffic correlation |
| Someone who seizes a device | Encrypted storage, app lock, disappearing messages | An unlocked or hacked device |
| Malicious member | Cannot impersonate others or forge admin actions | Can leak anything they read |
| Nearby radio listener | Content and names | May locate the transmitter |
| Malicious plugin or update | Isolation, limited permissions, signed code | Bugs in the sandbox itself |

## 3. Messages

Three layers:

1. **Event:** what was said or done, with fallback text for clients that do not know the type.
2. **Sealed message:** the encrypted event, readable only by the chat's members.
3. **Envelope:** what relays see: single-use routing tag, expiry and size class. No sender or recipient.

| | Full | Compact |
|---|---|---|
| Links | Internet, Wi-Fi, Bluetooth, files | LoRa and very slow links |
| Size | Padded to fixed classes | 64, 112 or 176 bytes; up to 140 bytes of text |
| Key setup, membership changes, media | Yes | No; uses keys agreed earlier |

- One event has one ID. If it arrives by several routes, it is shown once.
- Unknown versions are rejected. There is no downgrade.
- Radio messages in groups carry a 64-byte signature by default, leaving 76 bytes for text.
- The compact routing tag and nonce scheme is new and needs review by a cryptographer.

## 4. Encryption and identity

- Always on for native chats.
- 1:1 chats use a hybrid classical and post-quantum handshake and ratchet. A secret exchanged in person
  by QR code can be mixed in.
- Each device has its own keys. The identity key signs only the device list and prekeys, never messages.
- Algorithms can be replaced by protocol version.
- Groups start with sender keys over the 1:1 channels plus a signed membership graph. This is
  **provisional** until the partition test compares it with the alternatives.

## 5. Groups and spaces

- A **group** is one encrypted chat. A **space** is a community with several chats, roles and rules.
- Roles: owner, admin, moderator, member. Changes are signed and checked by every client.
- **Decided:** no permanent creator. Removing an owner needs two other owners to agree. The app
  encourages at least three owners. With fewer, owners cannot remove each other, and members can move
  to a new copy of the space.
- After a network split, removal wins. Additions made by a removed member during the split do not count.
- Removal changes the keys. The app shows who has not yet seen it.
- New members do not see older messages unless someone shares them.
- First target is about 100 members, to be measured. Larger communities may need a different scheme.
- The rules for adding, removing, promoting and demoting, and for changes that cross during a split:
  [group membership rules](2026-12-31-group-membership-rules.md).

## 6. Relays

- They store and forward ciphertext, and hold no accounts, member lists or space rules.
- Each contact has a separate mailbox address.
- New users get several relays automatically. Anyone can run one.
- Only accepted contacts can write to a mailbox. Each relay sets its own limits.
- Clients dial out to relays. User devices do not host onion services.

## 7. Modes

A mode chooses the route, never the encryption.

| Mode | Route | Contact sees your IP | Content |
|---|---|---|---|
| Private (default) | Tor | No | Text, images, files; large video is slow |
| Fast | Direct | Yes | Everything |
| Nearby | Local Wi-Fi, Bluetooth, carried file | On Wi-Fi | Depends on the link |
| Radio | LoRa | No | Short text |
| Mixnet (experimental) | Mixnet, desktop only | No | Text |

- **Decided:** modes can be set per space and per chat. Order: app default, space, chat; the nearest
  setting wins.
- **Decided:** a space can set a minimum protection level, shown before joining. Members can be stricter,
  not weaker. A modified client could ignore this, so it prevents mistakes, not malice.
- In 1:1 chats the stricter side applies.
- Switching to stricter is immediate. Switching to weaker asks first and says what is exposed.
- If no allowed route works, the message waits. Waiting messages keep their original protection.
- **Decided:** the UI shows mode, speed and supported content at a glance. Speed is measured from messages
  already sent, never from test pings.
- Each transport declares its protections and limits, so new ones need no UI changes.

## 8. Security indicators

**Decided:** thorough warnings whenever protection is reduced.

| Level | Behaviour | Examples |
|---|---|---|
| Info | Quiet icon | Not verified, sent by radio, bot present |
| Warning | Stays visible | Bridged member, contact sees your IP, outdated app |
| Blocking | Sending stops until the user decides | Verified contact's key changed, bridge joined, protection would drop |

- A chat's label reflects its weakest member.
- Core computes the state. Plugins and themes cannot hide, change or imitate it.
- Verified facts are shown separately from what another device claims.
- The app never calls a chat "safe".

## 9. Plugins

Client plugins are described in detail in the [plugin spec](2026-12-26-plugin-system.md), which takes
precedence.

| Type | Runs as | Reads messages | Network |
|---|---|---|---|
| Client plugin | WebAssembly in a process without system permissions, or data only | Chosen chats | Never together with reading |
| Space plugin (rules) | Same, on each member's device | Yes, locally | No |
| Space plugin (bot) | Labelled member with its own keys | What is addressed to it by default | Yes, outside our control |
| Transport | Separate process on desktop, built in on Android | Never | Yes |
| Bridge | Separate process, always labelled | Yes | Its own network and the app |

- Types share the manifest, signing, permissions and one "Who can see my messages?" screen, but not a
  runtime.
- Plugins never get keys, the contact list, security screens or other plugins.
- An update with more permissions or a new signing key needs approval again.
- A user's client plugins are visible only to that user.

### Plugins define packs

**Decided:** packs are part of the plugin system. A plugin can introduce a pack type and define its
format, import and export. Themes and sticker packs are the first two, shipped as built-in plugins using
the same public interface as everyone else.

A plugin that introduces a pack type declares:

- a format ID and version, a schema and a file extension
- import, export and migration, either declarative or in sandboxed code
- where the content appears, such as the theme picker or the sticker panel

The host provides the common parts: container, hashes, signatures, size limits, and checking and
re-encoding of images.

- **A pack file is only data.** Importing one never installs or runs code, even though a plugin
  defines its format.
- A pack names the plugin it needs. If that is missing, the app says so and never installs it by itself.
- Themes must pass contrast checks and cannot restyle security indicators.
- Stickers travel as encrypted attachments and are never loaded from a URL.
- Every pack type must pass a round trip: export, import, same content.

### Lean and work versions

Both use the same core. Workplace features such as channels, threads, tasks and search are plugins and
optional crates, and are absent from the lean build. Retention plugins are visible to all members.

## 10. Repository layout

**Decided:** `src/` and `tests/` at the root.

**Decided:** vertical slices. Each folder in `src/` is one capability with its rules, adapters and UI
together ([ADR-0006](../adr/0006-vertical-slices.md)).

```text
src/
  <slice>/     README.md, core/, adapters/<name>/, ui/ (only the parts it needs)
  sdk/         stable public API
  apps/        cli, desktop, android, ios, relay
tests/         architecture, e2e, support, devices, fuzz
packaging/     installers and store files
xtask/
docs/          adr, guardrails, protocol, research, specs
```

Supported systems, releases and the full layout are in
[Structure, supported systems and releases](2026-12-25-structure-and-releases.md). Proposed slices:

| Slice | Holds |
|---|---|
| `envelope` | Message format, codec, size classes |
| `crypto` | The only crates that touch cryptographic code |
| `identity` | Devices, keys, verification, contacts |
| `messaging` | Sending, receiving, storing and showing messages |
| `groups`, `spaces` | Membership, roles, community rules |
| `routes` | Modes and fallback policy; adapters for Tor, direct, files, Bluetooth, LoRa |
| `relays` | Mailboxes, for both client and server |
| `plugins`, `packs` | Permissions, sandbox, pack container; themes and stickers |
| `design` | Shared UI tokens and components |

- `core` parts do no I/O and read no clock or randomness directly
  ([ADR-0011](../adr/0011-core-does-no-io.md)).
- `core` parts depend only on other `core` parts. Rune is allowed only in `ui` parts and `apps`.
- The UI displays state and sends commands. It makes no decisions.
- UI code cannot open network connections. Release builds exclude Rune's networking and developer tools.
- Unit tests sit beside the code. Root `tests/` holds checks that cross crates.

## 11. Outside dependencies

| Stage | Meaning |
|---|---|
| 0 | Pinned and reviewed, with a seven-day delay for new versions |
| 1 | Core, except cryptography, has no outside crates |
| 2 | Audited cryptographic source imported with licence, test vectors and upstream record |
| 3 | Imported code trimmed, tested against upstream and reviewed |
| 4 | Core and cryptography build offline with no outside crates |

A ratchet check lets the count only go down. Tor, storage and Rune stay outside core, pinned and
mirrored. Someone must follow upstream security fixes for imported code.

## 12. Quality gates

`cargo xtask gate <tier>` is the only entry point, used by both hooks and CI.

| When | What |
|---|---|
| Commit | Format, secret scan, commit message |
| Push | Lint, build, tests, dependency policy, SBOM, vulnerability and workflow scans |
| Pull request | Full tests on three systems, Android build, simulated networks, e2e, short fuzzing, title check |
| Nightly | Vulnerability scan, long fuzzing, mutation tests, many simulated splits, real Tor |
| Release | Reproducible build, signatures, dependency list |

- Limits on file size and complexity are in [ADR-0007](../adr/0007-small-simple-code.md). Once the
  workspace is large, the push gate will test only affected crates.
- Every accepted ADR names the test that enforces it, and that test names the ADR.
- `docs/guardrails/` lists what is enforced and is checked against the ADRs.
- Security tests are written by a different agent than the code.
- Changes to guardrails, cryptography, test vectors or CI are separate and need owner approval.
- Every plugin permission has a hostile test plugin.
- A cryptographer outside the project reviews the design before any release claims to be secure.

## 13. Repository setup

Order of the first commits:

1. `build`: workspace, pinned toolchain, `xtask`, lefthook, Conventional Commits check
2. `ci`: the same gates on GitHub, pull request title check, pinned actions
3. `docs`: AGPL licence, README, SECURITY, CONTRIBUTING, code of conduct, `AGENTS.md`, `CLAUDE.md`
4. `docs`: issue forms, labels and pull request template
5. `test`: architecture tests and the first ADRs
6. `docs`: this spec and the research

GitHub:

- Squash merge, so the pull request title becomes the commit subject and follows the same rule.
- Pull request descriptions contain only Changes and Known risks, as bullet points. The author is assigned.
- Issue forms titled `Bug: `, `Feature: `, `Epic: ` and `Task: `. The first two have checks for
  duplicates and the code of conduct.
- The bug form warns people not to paste messages, contacts, keys or addresses. Logs are optional and
  redacted.
- Blank issues allowed. Security reports are private.
- Each milestone has an epic, with its features and tasks as sub-issues.

## 14. Build order

1. Foundation: repository, ADRs, guardrails, message format, network simulator
2. Partition test to choose group encryption
3. Two command-line clients: one relay, then Tor, then carried file
4. Rune app on desktop and Android, with modes and indicators
5. Groups and spaces
6. Plugins in a sandbox, with notifications, themes and stickers
7. Bluetooth, then LoRa
8. Finding plugins from others, then the first bridge

Each step gets its own detailed spec, and is a
[milestone](https://github.com/datadir-lab/alkanet/milestones). A ninth milestone covers the first release.

## 15. Open questions

- Visual identity, and a trademark check of the name
- Group encryption, after the partition test
- Legal identity for app signing
- Rune on real Android devices: keyboards, screen reader, battery
- How exposed Tor and other dependencies are to the recent elliptic-curve concerns: assessed in
  [research 15](../research/15-curve-exposure.md), with the gaps in [#202](https://github.com/datadir-lab/alkanet/issues/202) to
  [#205](https://github.com/datadir-lab/alkanet/issues/205)

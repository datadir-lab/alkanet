# Prior art: decentralised and privacy-focused messengers

Research date: 2026-12-25. Scope: architecture lessons for a messenger with keypair identity, replaceable ciphertext relays, relay-independent "spaces", plugins and many transports.

How to read this file:

- **[F]** = fact, stated by the linked source. A project's statement about itself is still only that project's claim.
- **[I]** = my inference.
- **[U]** = general background I did not verify in a source this session. Check before relying on it.
- Confidence is high / medium / low.
- Repository dates come from GitHub, GitLab and crates.io, read on 2026-12-25.

## Key findings

1. **The proposed base design is no longer novel. Marmot is very close to it.** Its spec uses Nostr public keys for identity and MLS for group keys, treats transport as replaceable, and requires redundant delivery so that no single relay matters ([Marmot README](https://github.com/marmot-protocol/marmot)). It has an MIT-licensed Rust implementation ([MDK](https://github.com/marmot-protocol/mdk)). What it lacks is roles beyond "admin", spaces, non-IP transports and a plugin model. **[F for the features; I for "very close"]** High confidence.
2. **Recommendation: option (b), assemble from Rust blocks, with Marmot/MDK evaluated first as the encrypted-group layer.** Do not invent a new group cryptography protocol. Put new work into spaces, roles, transports and plugins. Details are at the end. **[I]** Medium confidence.
3. **The hardest open question is long partitions.** Marmot v1 fixes its rewind window at 5 commits ([convergence spec](https://github.com/marmot-protocol/marmot/blob/HEAD/protocol-core/convergence.md)). That suits internet relays. It looks wrong for LoRa or multi-day shutdowns. p2panda is built for long offline periods, but says its APIs are not stable for production ([p2panda README](https://github.com/p2panda/p2panda)). **[F + I]** High confidence on the facts.
4. **No system lets you revoke an admin during a partition without a cost.** Matrix ended up giving room creators permanent, infinite power. Jami needs a vote of more than 50% of admins. p2panda applies both sides of a mutual removal. Marmot explicitly does not promise that an admin action prevails. Choose one rule, write it down, and show it to users.
5. **Money, not cryptography, was the main cause of project trouble in 2026.** Session laid off all staff and was later absorbed into another ecosystem. Briar went into maintenance mode after nearly closing. The Matrix.org Foundation still runs at a loss. SimpleX turned to equity crowdfunding.
6. **Networks centralise at the default setting.** Delta Chat says so directly and spent 30 months removing its own default relay. New profiles now pick three independent relays automatically ([Delta Chat, Nov 2026](https://delta.chat/en/2026-11-07-pin-messages-and-multi-relay-onboarding)). **Copy this from day one.**
7. **Any space open through a public link should be treated as public.** SimpleX states this and lets relays read public channel content while hiding who participates ([channels whitepaper](https://github.com/simplex-chat/simplex-chat/blob/stable/docs/protocol/channels-overview.md)). This also gives operators something they can moderate.
8. **Recent audits show where the bugs are: authority, not ciphers.** The 2026 SimpleX audit and the 2026 MDK audit both found forged or missing admin authorisation. Budget for tests and audits there.
9. **Licences matter.** p2panda, iroh, MDK, OpenMLS and the Nostr crates are MIT or Apache-2.0. libsignal is AGPL-3.0 and unsupported outside Signal. The upstream Reticulum licence has use restrictions and is not a normal open-source licence.

---

## 1. Comparison table

"Max group" gives a documented limit or recommendation, not a benchmark. No independent benchmark was found for any of these.

| System | Identity | Who stores what | Metadata exposed | Group model and max size | Multi-device | Licence / language | State, Dec 2026 |
|---|---|---|---|---|---|---|---|
| **Matrix / Element** | `@user:server`, tied to a homeserver | Every participating server stores the room DAG | Servers see membership, senders and state | Server-side DAG plus state resolution; no documented cap found | Yes, native | SDK Apache-2.0 Rust; Synapse AGPL-3.0 Python | Very active; Foundation loss-making |
| **SimpleX** | None; per-connection queues | Clients hold everything; relays queue ciphertext | Low; per-queue, no user ID | P2P groups designed for about 100; relay channels for large audiences | Weak: phone linked to desktop on the local network | AGPL-3.0, Haskell | Very active; venture and crowd equity |
| **Briar** | Keypair on device | Devices only, optional Mailbox | Very low (Tor) | Only the creator invites; group dissolves if creator leaves | No account backup | GPL-3.0-or-later, Java/Kotlin [U] | **Maintenance mode** |
| **Cwtch** | Tor v3 onion key | Untrusted servers, or a trusted group host | Very low (untrusted mode) | Untrusted groups have no roles; new Hybrid Groups have roles but a trusted host | Not verified | MIT, Go/Flutter [U] | Active, small, donation-funded |
| **Session** | Account keypair | Swarms of 5-7 staked nodes, 14 days | Low (onion routing) | 100 members; Communities on a single server | Yes, with recovery phrase | GPL-3.0 clients | Rescued; 2-3 developers mid-2026 |
| **Nostr (plain)** | secp256k1 key | Relays, usually plaintext public events | High for public use | NIP-29: the relay enforces membership | Same key on all devices | MIT crates | Active |
| **Marmot / White Noise** | Nostr key plus per-device MLS leaves | Relays hold encrypted events | Random group ID, timing, size; invitee visible on invites | MLS; flat admin list; no cap found | In progress; device-group spec is a draft | MIT Rust | Very active, pre-1.0 |
| **Delta Chat / chatmail** | OpenPGP key; addresses are now only routes | Devices; relays hold mail briefly | Random sender and receiver addresses, size | All members equal; "more than 150 not recommended" | Yes, independent devices | Core MPL-2.0 Rust; relay MIT | Very active, grant-funded |
| **XMPP / OMEMO** | `user@server` | Servers | Server sees contacts and rooms [U] | MUC hosted on one server [U] | Yes, per-device keys | Mixed | Active; OMEMO still Experimental |
| **Berty / Wesh** | Keypair | Members, over IPFS and OrbitDB | IPFS exposes peer IPs | Two CRDT logs per group; no cap found | Yes, account group | MIT or Apache-2.0, Go | Commits in 2026; protocol not thoroughly audited |
| **Tox** | Public key | Peers only | Contacts see your IP | Not verified | Not verified | GPL-3.0, C | Slow but alive; self-described experimental |
| **Jami** | X.509-style account and device keys | Git repository per conversation, on every device | DHT presence | Git swarm; ban needs more than 50% of admins; no cap found | Yes, history syncs | GPL-3.0-or-later, C++ | Active (release Nov 2026) |
| **Veilid / VeilidChat** | Keypair | DHT and members | Low by design; not independently verified | Cap 64; tested with "a handful" | Yes, recovery key | MPL-2.0 Rust | Active, beta, frequent breaking changes |
| **p2panda** | Ed25519 keys, nested groups for devices | Members' append-only logs | Depends on the application | Auth CRDT with four access levels; no cap found | Modelled as nested groups | MIT/Apache-2.0 Rust | Active, pre-1.0 |
| **Reticulum / LXMF** | Keypair, 16-byte destination hash | Propagation nodes hold encrypted messages | Low; unaudited | None in the LXMF format itself | Not verified | Custom restrictive licence, Python; Rust port EPL/GPL | Active upstream; community split |
| **Signal** | Phone number plus usernames | Devices; central queue | Central, but minimised | 1,000; service keeps no membership record | Up to 5 linked devices | AGPL-3.0, Rust core | Very active, about $50M/year estimate |

Sources for each row are in section 2.

---

## 2. System notes

### Matrix / Element

- **Identity and storage. [F]** Events must be signed by the server named in the `sender` field ([room v12 spec](https://spec.matrix.org/latest/rooms/v12/)). The server is therefore part of your identity.
- **Documented failures. [F]**
  - State resolution had "state resets", where a room returns to an older state although nobody revoked anything. Resets were seen in real public rooms, and a malicious server could trigger them. CVE-2025-49090 and CVE-2025-54315 covered these soundness issues ([Project Hydra](https://matrix.org/blog/2025/08/project-hydra-improving-state-res/)).
  - A malicious homeserver could add its own users to encrypted rooms and read later messages ([Albrecht et al., 2022](https://nebuchadnezzar-megolm.github.io/)). Many of the paper's findings were fixed. "Stop servers controlling group membership" is still the first goal in the project lead's October 2026 slides ([conference talk](https://cfp.2026.matrix.org/matrix-conference-2026/talk/7GYBAP/)).
- **Direction of travel. [F]** The same talk describes *Tachyon*: client-side state resolution over decentralised MLS, with servers only passing payloads. It also describes P2P Matrix. In July 2026 the P2P demo used an embedded server over iroh over Bluetooth and was "explicitly not yet secure" ([TWIM, 10 July 2026](https://matrix.org/blog/2026/07/10/this-week-in-matrix-2026-07-10/)).
- **[I]** Matrix is moving towards the same design proposed here: dumb relays and client-side authority. That supports the design. It also means a well-staffed competitor may ship it.
- **Money. [F]** FY2025 loss was 34% of costs, down from 50%. One Gold member supplied 50% of revenue ([annual report post](https://matrix.org/blog/2026/03/annual-report/)). In November 2026 the board reported revenue slightly under plan and an outstanding Element loan ([board minutes](https://matrix.org/blog/2026/11/governing-board-report-2026h1/)).

### SimpleX

- **Model. [F]** No user identifiers. Group profile and member list live on members' devices, and each message is sent separately to every member ([groups guide](https://simplex.chat/docs/guide/secret-groups.html)). Groups were designed for "not more than 100 or so" people, although some public groups reached thousands ([Jan 2025 post](https://github.com/simplex-chat/simplex-chat/blob/stable/blog/20250114-simplex-network-large-groups-privacy-preserving-content-moderation.md)).
- **Channels (v6.5, April 2026). [F]** The channel ID is the hash of a root key. Relays are interchangeable caches, and the owner's device holds the authoritative state. Losing all owner devices is the "catastrophic event" ([whitepaper](https://github.com/simplex-chat/simplex-chat/blob/stable/docs/protocol/channels-overview.md)).
- **Audit (Nov 2026). [F]** Trail of Bits reported 75 findings: 49 resolved, 12 partly resolved and 14 unresolved ([audit post](https://simplex.chat/blog/20261121-simplex-chat-security-audit-trail-of-bits-security-process.html)). Six were high severity. Three of those let a relay or group admin forge admin or owner authority ([findings list](https://simplex.chat/blog/20261123-trail-of-bits-security-audit-2026-findings.html)). The details come from SimpleX's own write-up. I did not open the auditor's PDF.
- **Money. [F, self-reported]** About 480,000 monthly users, $650,000 in donations and more than 1,000 community servers ([Aug 2026](https://simplex.chat/blog/20260819-simplex-chat-crowdfunding.html)). The company launched an equity crowdfunding round in August 2026.
- **[I]** The absence of any user ID is the source of both its best privacy property and its weak multi-device support. You cannot fully copy one without the other.

### Briar and Cwtch

- **Briar. [F]** The team decided in 2025 to shut down, then chose maintenance mode. Its stated unsolved problems were battery use, unreliable background operation on Android, no account backup, no file attachments, and hard contact adding ([July 2026](https://briarproject.org/news/2026-maintenance-mode/)). This is the most useful post-mortem in the set. Only the group creator can invite, and the group dissolves if the creator leaves ([manual](https://briarproject.org/manual/)).
- **Cwtch. [F]** Untrusted-server groups cost bandwidth in proportion to all groups on the server, so features were cut: no member list and no moderators. In 2026 it added Hybrid Groups with roles, kicks and message hiding. The price is a **trusted** host that sees messages and metadata ([Cwtch 1.17](https://docs.cwtch.im/blog/cwtch-1-17)).
- **[I]** Cwtch is direct evidence that communities ask for roles and moderation, and that hiding everything from the server makes those hard.

### Session

- **Model. [F]** Messages go to a swarm of 5-7 nodes. Attachments are limited to 10 MB and go to a **central file server** run by the foundation ([FAQ](https://getsession.org/faq)). Groups hold up to 100 people ([help page](https://sessionapp.zendesk.com/hc/en-us/articles/4439174358297-What-are-groups)).
- **Failure 1: forward secrecy. [F]** Session removed the Signal protocol because linked devices kept failing to decrypt. All devices shared one long-term key instead ([Dec 2025](https://getsession.org/session-protocol-v2)). Protocol v2 brings forward secrecy back, with keys rotated about every 12 hours. One-to-one encryption is implemented and device groups are in progress ([Oct 2026](https://getsession.org/blog/session-protocol-v2-update)).
- **Failure 2: money. [F]** A token-staked network of more than 1,500 nodes did not fund development. Employees were let go in April 2026, and by June the team was 2-3 developers ([June 2026](https://getsession.org/the-future-of-session)). On 16 December 2026 Session joined the Interfold ecosystem and plans to move to that project's token ([announcement](https://getsession.org/blog/session-is-joining-the-interfold-ecosystem)).
- **Disputed. [F]** A 2025 critique by the cryptographer Soatok covered lost forward secrecy and 128-bit key entropy. Session's representative disputed the practical impact ([thread](https://discuss.privacyguides.net/t/don-t-use-session-signal-fork-article/24006)). The forward-secrecy point stands, because Session itself is now fixing it.

### Nostr, Marmot and White Noise

- **Status change in 2026. [F]** NIP-EE is superseded by Marmot ([NIP-EE](https://github.com/nostr-protocol/nips/blob/master/EE.md)). Marmot's own first documents (the "MIPs") are now deprecated in favour of a reorganised spec marked "adopted" ([README](https://github.com/marmot-protocol/marmot)). The White Noise Flutter app is obsolete, and separate native apps are "in development" ([White Noise](https://github.com/marmot-protocol/whitenoise)). MDK is at v0.25.0-rc.3, dated 2026-12-25. Expect churn.
- **crates.io warning. [F]** `mdk-core` is at 0.8.0 from May 2026, while the repository is at 0.25 ([crates.io](https://crates.io/crates/mdk-core)). Use the repository, not the crate.
- **Metadata. [F]** Relays see a random group ID, a fresh sender key per event, timing and size. Invitations show the recipient's public key. KeyPackages are published under the account key ([Nostr transport spec](https://github.com/marmot-protocol/marmot/blob/HEAD/transports/nostr.md)).
- **Audits. [F]** Least Authority audited MDK in March 2026. It listed about 43 issues, including missing admin authorisation on commits, authorship not bound to the MLS sender, and no deterministic commit-race rule ([report PDF](https://leastauthority.com/wp-content/uploads/2026/03/Least-Authority-White-Noise-MDK-Final-Audit-Report.pdf)). The statuses I sampled were "Resolved"; I did not check them all. **[I]** The code has been reorganised since then, so that audit does not cover what you would use today.
- **Plain Nostr groups. [F]** Under NIP-29 a group is "only as durable as that relay's willingness" to host it ([NIP-29](https://github.com/nostr-protocol/nips/blob/master/29.md)). Avoid this model.

### Delta Chat / chatmail

- **Model. [F]** The profile is identified by its encryption key and reachable through whichever relays it uses. Contacts send to all of a contact's relays and follow changes automatically ([Nov 2026](https://delta.chat/en/2026-11-07-pin-messages-and-multi-relay-onboarding)). This is a working, deployed version of "identity not tied to a server".
- **Metadata. [F, self-reported]** Servers see only random sender and receiver addresses and message size ([help](https://delta.chat/en/help)). Dates are randomised within 5 days ([March 2026](https://delta.chat/en/2026-03-31-zero)).
- **Limits. [F]** No forward secrecy and no post-quantum encryption yet; both depend on Autocrypt v2. All group members have equal rights. More than 150 members is "not recommended" ([help](https://delta.chat/en/help)).
- **Reuse. [F]** The core is Rust ([chatmail/core](https://github.com/chatmail/core), v2.73.0 on 2026-12-21, MPL-2.0). It is not on crates.io under `deltachat`. It exposes a JSON-RPC server binary, which is the practical integration route. **[I]** It is a strong **bridge or transport** candidate. It is a poor base for role-based spaces.

### XMPP / OMEMO

- **[F]** OMEMO (XEP-0384) is still "Experimental" after 11 years, at version 0.9.1 of April 2026 ([XEP](https://xmpp.org/extensions/xep-0384.html)). NLnet funded an MLS-for-XMPP project ([grant](https://nlnet.nl/project/XMPP-MLS/)), but a January 2026 developer chat says that work was mostly deferred ([log](https://logs.xmpp.org/jdev/2026-01-08); seen as a search excerpt only, low confidence).
- **[I]** Lesson: optional encryption specified as an extension produces years of version fragmentation. Make encryption mandatory in the core protocol and version it there.

### Berty / Wesh, Tox, Jami, Veilid

- **Berty / Wesh. [F]** Groups use two CRDT logs, one for messages and one for metadata, over IPFS and OrbitDB. The authors say IPFS "is not privacy-focused" and any peer can resolve a peer ID to an IP address. The protocol is not thoroughly audited ([protocol doc](https://berty.tech/docs/protocol)). Weshnet had a release in November 2026. Go, so not directly reusable from Rust.
- **Tox. [F]** Self-described as experimental, with no formal independent audit ([README](https://github.com/TokTok/c-toxcore)). Contacts see your IP address ([FAQ](https://tox.chat/faq.html)). The handshake was known to be vulnerable to key compromise impersonation, which prompted a Noise redesign grant ([NLnet](https://nlnet.nl/project/Noise-Tox/)). I could not confirm that the redesign shipped.
- **Jami. [F]** Each conversation is a Git repository with signed commits, and it merges after a split. Conflicting bans during a partition leave the state "unclear", so banning needs more than 50% of admins. "History can not be deleted" ([swarm design](https://docs.jami.net/en_US/developer/jami-concepts/swarm.html)).
- **Veilid. [F]** Version 0.6.0 (15 December 2026) lists many breaking changes, including a routing-table reset on upgrade ([changelog](https://gitlab.com/veilid/veilid/-/blob/main/CHANGELOG.md)). VeilidChat groups are capped at 64, tested with "a handful", and a group whose admins are all gone cannot change its membership ([VeilidChat changelog](https://gitlab.com/veilid/veilidchat/-/blob/main/CHANGELOG.md)).

### p2panda and Keyhive

- **p2panda. [F]** Modular Rust crates for networking (on iroh), sync, access control and group encryption. Version 0.8.3 is dated 2026-12-08. The project says its APIs are "not yet considered stable for production use" ([README](https://github.com/p2panda/p2panda)). It is explicitly designed for LoRa, BLE and USB sticks ([site](https://p2panda.org/)). It is working with Dash Chat on a delay-tolerant mesh relay protocol; coding of the proof of concept was only starting in September 2026 ([post](https://p2panda.org/2026/09/16/dash-router-sync-api.html)).
- **Keyhive. [F]** Capability-based access control and BeeKEM concurrent group keys, in Rust. It is pre-alpha, unaudited, and says "DO NOT use this release in production" ([repo](https://github.com/inkandswitch/keyhive)). Read it for ideas only.

### Reticulum / LXMF

- **[F]** LXMF works over LoRa and packet radio, and propagation nodes store encrypted messages for offline users ([LXMF](https://github.com/markqvist/LXMF)). There is no external security audit; I saw this quoted from the [manual](https://reticulum.network/manual/whatis.html) in a search excerpt.
- **Licence. [F]** The licence forbids use in systems that can purposefully harm people, and use in AI training data ([LICENSE](https://github.com/markqvist/Reticulum/blob/HEAD/LICENSE)). A FOSDEM 2026 session says this prevents distribution in Debian and F-Droid ([FOSDEM](https://fosdem.org/2026/schedule/event/9NCWUR-reticulum_community_meetup_implementations_migration_and_future/)). The protocol itself was dedicated to the public domain in 2016 ([manual](https://reticulum.network/manual/whatis.html)).
- **Legal risk. [F]** The LXMF README now calls some reimplementations infringing derivatives, disputes machine-generated ports, and says users are personally liable. A Rust port exists (`lxmf` 0.20.0, EPL-2.0 or GPL-2.0-or-later) and claims to be an independent implementation ([LXMF-rs](https://github.com/FreeTAKTeam/LXMF-rs)). I did not determine whether the README's warning targets that project. **[I]** Get legal advice before shipping any Rust port. Run it as a separate process or optional plugin.

### Signal

- **[F]** The service says it holds no record of group membership, titles or attributes. Groups are limited to 1,000 ([groups](https://support.signal.org/hc/en-us/articles/360007319331-Group-chats)) and accounts to 5 linked devices ([linked devices](https://support.signal.org/hc/en-us/articles/360007320551-Linked-Devices)).
- **[F]** In 2023 it estimated needing about $50 million a year by 2025, with $6 million a year going on registration fees ([cost post](https://signal.org/blog/signal-is-expensive/)). Keypair identity avoids that SMS bill, but also removes the spam brake it provides **[I]**.
- **[F]** libsignal says "Use outside of Signal is unsupported" ([repo](https://github.com/signalapp/libsignal)).

### Newcomers, 2025-2026

- **bitchat. [F]** Bluetooth mesh plus Nostr, with Tor on by default, and now private groups and a LoRa bridge; public domain ([repo](https://github.com/permissionlesstech/bitchat)). It is the closest existing example of several transports in one app. Apple removed it from the China App Store in 2026 at the regulator's request ([9to5Mac](https://9to5mac.com/2026/04/06/apple-pulls-jack-dorseys-messaging-app-from-the-chinese-app-store/)). In July 2026 an Indian agency asked GitHub to remove its repositories ([ForkLog](https://forklog.com/en/india-demands-github-remove-bitchat-repositories/)). **[I]** App stores and code hosts are the real chokepoints. Plan signed builds, mirrors and F-Droid early.
- **Dash Chat. [F]** Built on p2panda and Tauri. Its site still lists end-to-end encryption as "coming soon" ([site](https://dashchat.org)).
- **Germ. [F]** MLS-based messaging on the AT Protocol, integrated into Bluesky in February 2026 and released on Android in November ([TechCrunch](https://techcrunch.com/?p=3094069), [The Register](https://theregister.com/security/2026/11/20/germ-network-infects-android-but-in-a-good-way/5311186); search excerpts only). Its team co-wrote one of the two decentralised MLS drafts.

---

## 3. Data model lessons

### Takeaway

Use a signed, hash-linked log of authority changes, resolved on clients. Keep it separate from messages. Limit how far back anything can be rewritten.

### Matrix state resolution and room version 12

- **[F]** Matrix applies changes without waiting for consensus and later rolls back what turns out to be unauthorised. State resolution v2.1 changed the starting state and replays more events ([Hydra](https://matrix.org/blog/2025/08/project-hydra-improving-state-res/)).
- **[F]** Room IDs became the hash of the create event. Room creators have infinite power that cannot be changed after creation ([v12 spec](https://spec.matrix.org/latest/rooms/v12/)). The stated reason is that a creator's server could already control the room by backdating events, so v12 made the real hierarchy explicit.
- **[I] Copy:** a space ID that is the hash of its genesis record, and an explicit root authority. **Avoid:** trusting timestamps, naming a server in the ID, and replaying authority from unbounded history.
- **[I]** Matrix needed roughly a decade of production use to find these bugs. This is the strongest argument against writing your own resolution algorithm casually. If you write one, model-check it and property-test it.

### Revoking an admin during a partition

| System | Rule | Cost |
|---|---|---|
| Matrix v12 | Creators outrank everyone, permanently | A lost or compromised creator key is fatal; the remedy is a new room |
| p2panda ("strong removal") | A removal voids the removed manager's concurrent actions; mutual removals both apply ([post](https://p2panda.org/2025/07/28/access-control.html)) | A group can lose all its managers; a removed manager who ignores the demotion can demote everyone else |
| Jami | A vote of more than 50% of admins ([doc](https://docs.jami.net/en_US/developer/jami-concepts/swarm.html)) | Cannot act when admins are offline |
| Marmot | All clients deterministically pick one commit branch | "Neither G3 nor G4 promises an administrative action will prevail" under continued competition ([threat model](https://github.com/marmot-protocol/marmot/blob/HEAD/security-considerations.md)) |
| SimpleX channels | Single owner now; any-owner-decides next, then M-of-N ([whitepaper](https://github.com/simplex-chat/simplex-chat/blob/stable/docs/protocol/channels-overview.md)) | A lost owner device kills the channel unless backed up |

p2panda's authors list the alternatives: seniority ranking (open to Sybil attack), remove both, or highest hash (can be gamed) ([Aug 2025](https://p2panda.org/2025/08/27/notes-convergent-access-control-crdt.html)). They say it is still open which strategies work well for users.

**[I] Suggested rule for spaces.** This is a design proposal, not an established result.

1. A root key, ideally an M-of-N set, kept offline and able to settle any dispute.
2. Ranked roles, where a higher rank always beats a lower one in concurrent conflicts.
3. Between equals, removal wins and both removals apply. The root then repairs the space.
4. A checkpoint signed by the root, after which older operations are refused. This stops a removed admin from claiming "I wrote this before you removed me".
5. A visible "contested" state in the interface instead of a silent rollback.

### MLS without a central server

- **[F]** MLS expects one ordered commit per epoch. Two different drafts are both called "DMLS". *Decentralized MLS* keeps forks as a tree and may need a lot of storage. *Distributed MLS* gives each sender its own group, costs O(n) per operation and loses shared context. An Element cryptographer called the distributed version "more ready-to-use" ([FOSDEM 2026](https://www.uhoreg.ca/documents/fosdem-2026/__/dmls_vs_dmls.html)).
- **[F]** Retaining keys to process forks significantly reduces forward secrecy ([draft-kohbrok](https://datatracker.ietf.org/doc/draft-kohbrok-mls-dmls/); search excerpt). I found no draft adopted by the IETF working group.
- **[F]** Marmot takes a third route: ordinary MLS, competing commits, a deterministic winner and a 5-commit rewind limit. Commits older than the limit are dropped ([MDK convergence](https://github.com/marmot-protocol/mdk/blob/HEAD/docs/marmot-architecture/distributed-convergence.md)).
- **[I]** If two halves of a group are apart for more than 5 commits, they probably cannot merge automatically and one side must rejoin. **Test this first.** It decides whether Marmot fits your LoRa goal.

### History sync, deletion and disappearing messages

- **[F]** MLS removal does not erase what a former member copied ([Marmot threat model](https://github.com/marmot-protocol/marmot/blob/HEAD/security-considerations.md)). Jami cannot delete history at all, because it lives in a Git chain.
- **[F]** Forward secrecy only helps if messages are actually deleted ([Delta Chat help](https://delta.chat/en/help)).
- **[F]** Marmot can publish a group's retention policy to relays as an expiry tag, which reveals the policy ([Nostr transport](https://github.com/marmot-protocol/marmot/blob/HEAD/transports/nostr.md)).
- **[I] Design rules:**
  - Hash-link the authority log. Never put message bodies in a chain that cannot be pruned; store only their hashes, or leave them out.
  - Call it "deletion request" in the interface, not "deleted everywhere".
  - Give new members history through an explicit, member-chosen key share. Never do it silently.

---

## 4. Reusable Rust components

Versions and licences are from crates.io or the repository, read 2026-12-25.

| Component | Version, date | Licence | Assessment **[I]** |
|---|---|---|---|
| [iroh](https://crates.io/crates/iroh) | 1.7.0, 2026-12-10 | MIT / Apache-2.0 | **Use.** [1.0 shipped in June 2026](https://www.iroh.computer/blog/v1). Run your own relays: the free public ones are rate-limited and meant for testing ([docs](https://docs.iroh.computer/concepts/relays)). It exposes IPs to peers unless wrapped |
| [iroh-blobs](https://crates.io/crates/iroh-blobs) | 0.105.0, 2026-11-13 | MIT / Apache-2.0 | Good candidate for media; pre-1.0 |
| [openmls](https://crates.io/crates/openmls) | 0.10.0, 2026-12-22 | MIT | **Use**, directly or through MDK |
| [MDK](https://github.com/marmot-protocol/mdk) | 0.25.0-rc.3, 2026-12-25 | MIT | **Evaluate first.** Engine is separate from Nostr transport by design |
| [nostr](https://crates.io/crates/nostr) | 0.45.11, 2026-12-14 | MIT | Good for a Nostr transport or bridge |
| [p2panda crates](https://crates.io/crates/p2panda-auth) | 0.8.3, 2026-12-08 | MIT / Apache-2.0 | **Evaluate second.** Best fit for offline-first roles; pre-1.0 |
| [matrix-sdk](https://crates.io/crates/matrix-sdk) | 0.21.0, 2026-12-17 | Apache-2.0 | Production-ready by its [own statement](https://github.com/matrix-org/matrix-rust-sdk); use for a bridge |
| [chatmail core](https://github.com/chatmail/core) | 2.73.0, 2026-12-21 | MPL-2.0 | Good bridge through JSON-RPC |
| [veilid-core](https://crates.io/crates/veilid-core) | 0.6.0, 2026-12-15 | MPL-2.0 | Watch; breaking changes too frequent for a core dependency |
| [arti-client](https://crates.io/crates/arti-client) | 0.49.0, 2026-12-01 | MIT / Apache-2.0 | Tor from Rust; assessed elsewhere |
| [lxmf](https://crates.io/crates/lxmf) | 0.20.0, 2026-12-23 | EPL-2.0 or GPL-2.0-or-later | Optional plugin only; licence and legal questions |
| [libsignal](https://github.com/signalapp/libsignal) | 0.110.0, 2026-12-18 | AGPL-3.0 | Avoid as a dependency unless you choose AGPL; unsupported |
| [Keyhive](https://github.com/inkandswitch/keyhive) | pre-alpha | Apache-2.0 | Read, do not ship |

**[I] Licence effect.** MIT, Apache-2.0 and MPL-2.0 parts can all go into an app under any licence you choose, including AGPL-3.0. Linking libsignal or SimpleX code would effectively force AGPL-3.0 on the combined app. This is not legal advice.

---

## 5. Moderation, spam and illegal content

### Takeaway

What works is layered: rules inside each space, opt-in shared filters, and operators who can refuse content they are told about. What fails is leaving volunteers alone with an open federation.

### What has worked

- **Opt-in policy servers (Matrix). [F]** A room chooses a filter service that checks events before they are shown. The Foundation reports more than 5 million events checked and a "marked reduction" in harmful content ([Dec 2025](https://matrix.org/blog/2025/12/policyserv/)). No independent measurement was found.
- **Report-based blocking under encryption (SimpleX). [F]** A user reports a public group link, a bot joins, and the operator blocks those specific files and links. Nothing is scanned ([Jan 2025](https://github.com/simplex-chat/simplex-chat/blob/stable/blog/20250114-simplex-network-large-groups-privacy-preserving-content-moderation.md)). It works only where an outsider can join.
- **Friction and roles. [F]** Admission review, block-for-all, and timed rejoin bans (SimpleX), and hide-by-default with moderator approval (Cwtch) are shipped features.

### What failed

- **Open federation with volunteer moderators. [F]** Fedora's Matrix channels had near-daily attacks posting child sexual abuse material, mostly from untrusted external servers, and a minor saw it ([Fedora ticket, 2025](https://pagure.io/Fedora-Council/tickets/issue/530)).
- **Reputation. [F]** Extremist networks promoted SimpleX as Telegram tightened its rules ([GNET, Aug 2025](https://gnet-research.org/2025/08/07/remaining-and-expanding-is-munasirin-and-the-pro-islamic-state-ecosystem-on-simplex-chat/)). **[I]** Assume this will happen to you, and prepare a public policy before launch.
- **Relay-owned groups. [F]** NIP-29 makes the relay the moderator, so moderation and hosting fail together.

### Consequences for the design **[I]**

1. Contact from strangers is off by default. Requests need an invite, or a cost such as proof of work or a token.
2. Do not auto-download or preview media from people outside your contacts, or in newly joined open spaces.
3. Relays get a standard, signed, public way to refuse a blob ID or space ID, with a reason clients can show. This also serves transparency.
4. Spaces can subscribe to signed blocklists. Never ship a hidden global one.
5. "Ungovernable" should mean that nobody can seize the network. It cannot mean that nobody moderates, or operators will leave.

---

## 6. Multi-device and recovery without an account server

| Approach | Example | Problem |
|---|---|---|
| One shared long-term key | Session v1, plain Nostr | No forward secrecy; an attacker can link a device unseen ([Session](https://getsession.org/session-protocol-v2)) |
| Clone the profile | Delta Chat | Works well; currently without forward secrecy |
| Per-device keys under an account identity | Marmot, Matrix, p2panda nested groups | Complex; a stolen device can add or remove its siblings ([Marmot](https://github.com/marmot-protocol/marmot/blob/HEAD/security-considerations.md)) |
| Phone as remote control | SimpleX | Not real multi-device |

- **[F]** Session and Marmot arrived separately at the same answer in 2026: a hidden group containing only your own devices, with on-screen confirmation when a new one is linked ([Session, Oct 2026](https://getsession.org/blog/session-protocol-v2-update); [Marmot device group, draft](https://github.com/marmot-protocol/marmot/blob/HEAD/features/device-group.md)). Berty's account group is an older version of the idea.
- **[F]** Signal's backups use a 64-character key that only the user holds, and losing it is final ([Signal](https://signal.org/blog/introducing-secure-backups/)). A 2026 phishing campaign targets exactly those keys ([Malwarebytes](https://www.malwarebytes.com/blog/news/2026/05/signal-users-targeted-in-backup-stealing-phishing-attacks); search excerpt).
- **[I] Suggested design:** an offline account root key that only signs device certificates; per-device keys; a hidden device group for sync; an encrypted backup blob that any relay can hold; a recovery phrase, plus optional splitting among trusted contacts. Build this **before** groups. Session shows how costly it is to retrofit.

---

## 7. Relay operators: money, protection, centralisation

### Why relay networks centralise

- **Defaults. [F]** "Most people go with the default choice... that centralizes in practice a network that is decentralized in theory, as happens with Matrix and the Fediverse today" ([Delta Chat, Nov 2026](https://delta.chat/en/2026-11-07-pin-messages-and-multi-relay-onboarding)). matrix.org had 234,000 daily active users in 2025; the open federation as a whole had 1.15 million *monthly* users ([annual report](https://matrix.org/foundation/reports/2025%20Public%20Annual%20Report.pdf)). These are different measures, so do not turn them into a percentage.
- **Costs. [F]** A peer-reviewed study of Nostr with 2023 data estimated that 95% of free relays could not cover costs from donations, and 20% were down more than 40% of the time. Spreading worked, however: over 90% of posts survived removing the top 30 relays ([arXiv 2402.05709](https://arxiv.org/html/2402.05709v2)). The data is three years old.
- **[I]** Other forces are push notifications (few parties hold the Apple and Google credentials), spam pressure that favours large operators, and media storage. Session's central file server is an example of the last.

### Funding models tried

| Model | Example | Result |
|---|---|---|
| Donations | Session 2026, Briar, SimpleX | Kept projects alive; did not fund full teams |
| Token staking | Session | More than 1,500 nodes, but development funding ran out |
| Grants | Delta Chat, p2panda, Briar | Works for years with small teams; not a business |
| Membership plus paid accounts | Matrix.org | Loss shrinking, still a loss |
| Equity and prepaid credits | SimpleX | Too early to judge; credits not confirmed as launched |

- **[F]** Chatmail relays run as "cheap and dumb servers" that delete messages automatically, operated by independent groups ([help](https://delta.chat/en/help), [relay list](https://chatmail.at/relays)).
- **[I]** The cheapest protection for operators is having little to hand over: ciphertext only, short retention, small quotas, no accounts. SimpleX reports 12 law enforcement requests in 2025, with no responsive information provided ([transparency report](https://simplex.chat/transparency/)). Operator liability by country is a legal question I did not research.
- **[I] Copy from Delta Chat:** no default relay; ask several independent operators; three relays per user; contacts follow relay changes automatically. Add a rule that at least two of the three belong to different operators and countries.

---

## 8. What to copy, what to avoid

| Copy | From |
|---|---|
| Three automatically chosen relays per identity, followed by contacts | Delta Chat |
| Space ID is the hash of the genesis key; relays are disposable caches | SimpleX channels, Matrix v12 |
| Open spaces treated as public; hide participants instead | SimpleX |
| Group engine separate from transport; deterministic commit choice | Marmot |
| Auth log as a CRDT with a replaceable resolver | p2panda |
| Hidden device group with on-screen confirmation | Marmot, Session v2 |
| Opt-in, visible policy services | Matrix |
| Several transports chosen automatically | bitchat, Briar |

| Avoid | Seen in |
|---|---|
| Server name inside the user or room ID | Matrix, XMPP |
| Relays or servers deciding membership | Matrix, NIP-29 |
| Unsigned role or member introductions | SimpleX audit, MDK audit |
| History that can never be pruned | Jami |
| Shared account key across devices | Session v1 |
| Optional or later encryption | XMPP, early Delta Chat; Dash Chat today |
| A token as the funding plan | Session |
| Pure peer-to-peer on phones with no store-and-forward | Briar, Tox |
| Custom "ethical" licence terms | Reticulum |

---

## 9. Recommendation

**Choose (b): assemble from existing Rust building blocks, and try to adopt Marmot rather than design your own encrypted-group layer.** Contribute upstream where the need is general. Confidence: medium. Everything in this section is **[I]**.

### The three options

| | (a) Build on or contribute to an existing protocol | (b) Assemble from Rust blocks | (c) New protocol from scratch |
|---|---|---|---|
| Best candidate | Marmot; Delta Chat core for simple chats | iroh + OpenMLS/MDK + own signed authority log (or p2panda-auth) | Everything custom |
| Fit with your design | Marmot: identity, relays and transport neutrality fit; spaces and roles missing | High; you decide the space layer | Total |
| Time to something usable | Shortest | Medium | Longest |
| Security risk | Lowest where audited, but audits are already behind the code | Medium: the joins between blocks are yours | Highest |
| Network effect | Some existing users | None at first; bridges help | None |
| Control | Shared; upstream can change direction | High | Full |
| Main danger | Fast-moving pre-1.0 upstream; Nostr key type | Integration work; two authority models drifting apart | Repeating a decade of Matrix's bugs, unfunded |

### Suggested split

- **Adopt:** iroh for direct connections, OpenMLS (through MDK if the test below passes) for group keys, Arti for Tor.
- **Build:** the space layer (genesis, roles, rules, checkpoints), the transport interface, relay selection, the plugin host with visible permissions, and bridges.
- **Bridge, do not merge:** Matrix, Delta Chat, plain Nostr, LXMF.
- **Start with:** one-to-one chats and small groups with real multi-device. Then private spaces. Open spaces last.

### Two tests before committing (weeks, not months)

1. **Partition test.** Split a 20-member MDK group in half, make more than 5 commits on each side, then reconnect. Include an admin removal on each side. Record who loses messages or must rejoin. Run the same scenario with p2panda-spaces.
2. **Extension test.** Add a "role" component to a Marmot group without forking the engine. Ask the maintainers whether they would accept it upstream.

If Marmot fails the partition test but p2panda passes, use p2panda for spaces and accept its weaker maturity. If both fail, use ordinary MLS with a **designated committer per space**, replaceable by the root key. You then lose the ability to change membership while the committer is unreachable, but the result is simple and auditable.

### What would change my mind

- **Towards (a), Marmot fully:** upstream accepts roles and long partitions, reaches 1.0, and gets a fresh audit. Then building separately would be wasteful.
- **Towards (a), Matrix:** Tachyon or P2P Matrix ships as a stable, specified, audited release. It would then meet most of your goals with far more funding.
- **Towards (a), Delta Chat:** you decide you do not need roles or large spaces. It already delivers most of the remainder today.
- **Towards (c):** only if LoRa-first use becomes the main goal, because MLS message sizes may not fit. Even then, reuse LXMF's published format before inventing one.
- **Towards not building at all:** you cannot name funding or at least two committed maintainers for three years. Briar and Session both had better starting conditions.

---

## 10. What I could not verify

- **Real maximum group sizes.** I found stated limits and recommendations, no independent benchmarks.
- **Marmot's behaviour in long partitions.** I read the spec and inferred the outcome. I did not run it. This is the biggest uncertainty in the recommendation.
- **Marmot funding.** MDK's licence names an "Internet Privacy Foundation"; I found nothing about its budget.
- **Resolution status of every MDK audit issue,** and details of the separate whitenoise-rs and protocol reviews.
- **Autocrypt v2 delivery date.** Delta Chat's help says 2026; it had not shipped by its own help page.
- **Repository activity is not health.** Berty has 2026 commits, but I found no roadmap, funding or audit news.
- **Veilid and Jami funding,** and multi-device support in Cwtch, Tox and LXMF.
- **Cwtch and Briar implementation languages, and Cwtch's licence,** are from background knowledge. Cwtch's Git server refused my requests. Briar's licence is confirmed by its F-Droid listing.
- **SimpleX audit details** come from the vendor's post, not the auditor's PDF.
- **Legal exposure of relay operators** by jurisdiction.

---

## 11. Sources

Opened directly unless marked *(excerpt)*, which means I saw only a search excerpt.

**Matrix:** [room v12 spec](https://spec.matrix.org/latest/rooms/v12/) · [Project Hydra](https://matrix.org/blog/2025/08/project-hydra-improving-state-res/) · [policyserv](https://matrix.org/blog/2025/12/policyserv/) · [annual report post](https://matrix.org/blog/2026/03/annual-report/) · [annual report PDF](https://matrix.org/foundation/reports/2025%20Public%20Annual%20Report.pdf) · [board report 2026H1](https://matrix.org/blog/2026/11/governing-board-report-2026h1/) · [Next Generation Matrix talk](https://cfp.2026.matrix.org/matrix-conference-2026/talk/7GYBAP/) · [TWIM 2026-07-10](https://matrix.org/blog/2026/07/10/this-week-in-matrix-2026-07-10/) · [Megolm vulnerabilities](https://nebuchadnezzar-megolm.github.io/) · [matrix-rust-sdk](https://github.com/matrix-org/matrix-rust-sdk) · [Fedora CSAM ticket](https://pagure.io/Fedora-Council/tickets/issue/530)

**SimpleX:** [channels whitepaper](https://github.com/simplex-chat/simplex-chat/blob/stable/docs/protocol/channels-overview.md) · [groups guide](https://simplex.chat/docs/guide/secret-groups.html) · [v6.5 post](https://simplex.chat/blog/20260430-simplex-channels-v6-5-consortium-crowdfunding-freedom-of-speech.html) · [moderation post](https://github.com/simplex-chat/simplex-chat/blob/stable/blog/20250114-simplex-network-large-groups-privacy-preserving-content-moderation.md) · [crowdfunding](https://simplex.chat/blog/20260819-simplex-chat-crowdfunding.html) · [2026 audit](https://simplex.chat/blog/20261121-simplex-chat-security-audit-trail-of-bits-security-process.html) · [2026 findings](https://simplex.chat/blog/20261123-trail-of-bits-security-audit-2026-findings.html) · [transparency](https://simplex.chat/transparency/) · [GNET study](https://gnet-research.org/2025/08/07/remaining-and-expanding-is-munasirin-and-the-pro-islamic-state-ecosystem-on-simplex-chat/)

**Briar and Cwtch:** [Briar maintenance mode](https://briarproject.org/news/2026-maintenance-mode/) · [Briar manual](https://briarproject.org/manual/) · [Briar on F-Droid](https://f-droid.org/en/packages/org.briarproject.briar.android/) · [Cwtch 1.17](https://docs.cwtch.im/blog/cwtch-1-17)

**Session:** [FAQ](https://getsession.org/faq) · [group limit](https://sessionapp.zendesk.com/hc/en-us/articles/4439174358297-What-are-groups) · [Protocol v2](https://getsession.org/session-protocol-v2) · [v2 update](https://getsession.org/blog/session-protocol-v2-update) · [future of Session](https://getsession.org/the-future-of-session) · [Interfold](https://getsession.org/blog/session-is-joining-the-interfold-ecosystem) · [Soatok discussion](https://discuss.privacyguides.net/t/don-t-use-session-signal-fork-article/24006)

**Nostr and Marmot:** [Marmot spec](https://github.com/marmot-protocol/marmot) · [convergence](https://github.com/marmot-protocol/marmot/blob/HEAD/protocol-core/convergence.md) · [threat model](https://github.com/marmot-protocol/marmot/blob/HEAD/security-considerations.md) · [Nostr transport](https://github.com/marmot-protocol/marmot/blob/HEAD/transports/nostr.md) · [device group](https://github.com/marmot-protocol/marmot/blob/HEAD/features/device-group.md) · [MDK](https://github.com/marmot-protocol/mdk) · [White Noise](https://github.com/marmot-protocol/whitenoise) · [MDK audit PDF](https://leastauthority.com/wp-content/uploads/2026/03/Least-Authority-White-Noise-MDK-Final-Audit-Report.pdf) · [NIP-EE](https://github.com/nostr-protocol/nips/blob/master/EE.md) · [NIP-29](https://github.com/nostr-protocol/nips/blob/master/29.md) · [Nostr study](https://arxiv.org/html/2402.05709v2)

**Delta Chat:** [help](https://delta.chat/en/help) · [Nov 2026](https://delta.chat/en/2026-11-07-pin-messages-and-multi-relay-onboarding) · [March 2026](https://delta.chat/en/2026-03-31-zero) · [core](https://github.com/chatmail/core) · [relay](https://github.com/chatmail/relay) · [relay list](https://chatmail.at/relays)

**p2panda and decentralised MLS:** [p2panda](https://github.com/p2panda/p2panda) · [access control](https://p2panda.org/2025/07/28/access-control.html) · [CRDT notes](https://p2panda.org/2025/08/27/notes-convergent-access-control-crdt.html) · [Dash Router](https://p2panda.org/2026/09/16/dash-router-sync-api.html) · [Keyhive](https://github.com/inkandswitch/keyhive) · [DMLS vs DMLS](https://www.uhoreg.ca/documents/fosdem-2026/__/dmls_vs_dmls.html) · [draft-kohbrok-mls-dmls](https://datatracker.ietf.org/doc/draft-kohbrok-mls-dmls/) *(excerpt)*

**Others:** [XEP-0384](https://xmpp.org/extensions/xep-0384.html) · [XMPP MLS grant](https://nlnet.nl/project/XMPP-MLS/) *(excerpt)* · [jdev log](https://logs.xmpp.org/jdev/2026-01-08) *(excerpt)* · [Wesh protocol](https://berty.tech/docs/protocol) · [c-toxcore](https://github.com/TokTok/c-toxcore) · [Tox FAQ](https://tox.chat/faq.html) · [Noise-Tox](https://nlnet.nl/project/Noise-Tox/) *(excerpt)* · [Jami swarm](https://docs.jami.net/en_US/developer/jami-concepts/swarm.html) · [Veilid changelog](https://gitlab.com/veilid/veilid/-/blob/main/CHANGELOG.md) · [VeilidChat changelog](https://gitlab.com/veilid/veilidchat/-/blob/main/CHANGELOG.md) · [Reticulum licence](https://github.com/markqvist/Reticulum/blob/HEAD/LICENSE) · [LXMF](https://github.com/markqvist/LXMF) · [Reticulum manual](https://reticulum.network/manual/whatis.html) · [LXMF-rs](https://github.com/FreeTAKTeam/LXMF-rs) · [FOSDEM Reticulum session](https://fosdem.org/2026/schedule/event/9NCWUR-reticulum_community_meetup_implementations_migration_and_future/) *(excerpt)* · [libsignal](https://github.com/signalapp/libsignal) · [Signal groups](https://support.signal.org/hc/en-us/articles/360007319331-Group-chats) · [Signal linked devices](https://support.signal.org/hc/en-us/articles/360007320551-Linked-Devices) · [Signal costs](https://signal.org/blog/signal-is-expensive/) · [Signal backups](https://signal.org/blog/introducing-secure-backups/) · [Signal backup phishing](https://www.malwarebytes.com/blog/news/2026/05/signal-users-targeted-in-backup-stealing-phishing-attacks) *(excerpt)* · [iroh 1.0](https://www.iroh.computer/blog/v1) · [iroh relays](https://docs.iroh.computer/concepts/relays) · [bitchat](https://github.com/permissionlesstech/bitchat) · [bitchat in China](https://9to5mac.com/2026/04/06/apple-pulls-jack-dorseys-messaging-app-from-the-chinese-app-store/) *(excerpt)* · [bitchat in India](https://forklog.com/en/india-demands-github-remove-bitchat-repositories/) · [Dash Chat](https://dashchat.org) · [Germ, TechCrunch](https://techcrunch.com/?p=3094069) *(excerpt)* · [Germ, The Register](https://theregister.com/security/2026/11/20/germ-network-infects-android-but-in-a-good-way/5311186) *(excerpt)*

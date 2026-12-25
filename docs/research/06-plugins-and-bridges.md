# Plugins and bridges: isolation, permissions, supply chain

Research date: 25 December 2026. Scope: native desktop, macOS and Android; Rust; no browser client.

How to read this:

- **Fact** lines carry a URL. I opened the page unless the line says "snippet only".
- **Inference** marks my own reasoning. Confidence is high, medium or low.
- Section 10 lists what I could not verify.

## Key findings

1. **No single sandbox is enough.** In 2026 Wasmtime published critical sandbox-escape bugs in April, October and December. One December bug also affects its Pulley interpreter. Plan for "WASM inside a powerless OS process", not "WASM instead of one". (Facts in section 1; conclusion is inference, high confidence.)
2. **An interpreter fits this product better than a JIT.** It avoids the macOS JIT entitlement and sits closer to Google Play's interpreter exception. Zellij, a Rust app with WASM plugins, moved from Wasmtime to the wasmi interpreter for simplicity. Recommended: **wasmi in an isolated process**. The main cost is that its README does not mention Component Model support.
3. **Permission prompts will not stop exfiltration.** In one study only about one in six people noticed Android install-time permissions. The rule must be structural: a plugin instance that can read messages gets no network, no links that open by themselves, and no writes outside the same conversation.
4. **Webviews are a poor plugin UI.** Delta Chat denied all network access to in-chat web apps, and data still leaked through WebRTC and DNS prefetch. Use declarative UI drawn by the host.
5. **Update hijack is the dominant real-world failure.** Extensions are bought, or accounts are taken over, and a poisoned update goes out automatically. Pin by hash, never auto-update across a permission or publisher change, and log every release publicly.
6. **Do not show a user's client plugins to their contacts by default.** It leaks information about the user and nobody can verify it. Show what *receives plaintext as a separate party* (bots, bridges). Remote attestation would tie trust to Google or to hardware vendors.
7. **A bridge is a participant that ends encryption, not a plugin that extends it.** On-device bridges keep the other network's encryption up to your own device. Server bridges do not. Both need a permanent label in the conversation.
8. **The four types should not share one execution host.** Share the manifest, signing, log and "what is installed" screen. Use three separate runtimes.

## 1. Isolation technology

### Status in December 2026

| Runtime | Latest release | Execution | Notes |
|---|---|---|---|
| Wasmtime | [52.0.1, 22 Dec 2026](https://github.com/bytecodealliance/wasmtime/releases) | JIT, AOT, or Pulley interpreter | Component Model is Tier 1 |
| wasmi | [2.0.6, 11 Dec 2026](https://github.com/wasmi-labs/wasmi/releases) | Interpreter only | Fuel metering, `no_std`, WASI preview 1 |
| Extism | [1.42.0, Dec 2026](https://github.com/extism/extism/releases) | Wraps Wasmtime | Main branch [pins Wasmtime 50.0.4](https://raw.githubusercontent.com/extism/extism/main/runtime/Cargo.toml) |
| Wasmer | [7.6.0, 4 Dec 2026](https://github.com/wasmerio/wasmer/releases) | Several backends | Not studied further |
| WAMR | [2.4.6, 17 Nov 2026](https://github.com/bytecodealliance/wasm-micro-runtime/releases) | C runtime | Not studied further |

**Component Model and WASI**

- Fact: WASI 0.3.0 was [ratified by the WASI Subgroup](https://bytecodealliance.org/articles/WASI-0.3), and the [release page](https://wasi.dev/releases/wasi-p3) dates it 11 June 2026 (snippet only).
- Fact: Component Model 1.0 [needs implementations in at least two browser engines](https://bytecodealliance.org/articles/the-road-to-component-model-1-0), and WASI 1.0 depends on it (snippet only). I found no firm date for either.
- Fact: Wasmtime lists `component-model` and `component-model-async` as [Tier 1](https://docs.wasmtime.dev/stability-tiers.html).

**Platform support in Wasmtime**

- Fact: Apple Silicon macOS is Tier 2 (missing continuous fuzzing). Android on arm64 and x86_64 is [Tier 3](https://docs.wasmtime.dev/stability-tiers.html) (missing CI testing and a full-time maintainer). Pulley is Tier 2.
- Fact: The security policy says a bug ["must affect a tier 1 platform or feature"](https://docs.wasmtime.dev/security-what-is-considered-a-security-vulnerability.html) to count as a vulnerability. The project did still publish critical aarch64 advisories this year.
- Fact: Android is ["supported but less well tested"](https://docs.wasmtime.dev/stability-platform-support.html).
- Inference (medium): Wasmtime works on both target platforms, but an Android-only escape may not get a formal advisory.

### Security history

**Wasmtime**

- Fact, April 2026: 12 advisories, two critical: a Winch backend bug and an [aarch64 Cranelift miscompile](https://bytecodealliance.org/articles/wasmtime-security-advisories). The team found eleven with LLM-based tools.
- Fact, October 2026: an [aarch64 `br_table` escape](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-mghf-wjfp-p5xm) (CVSS 9.9) that had been present since 2020, and an [all-architecture miscompile](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-897f-g5gm-fmxm) in versions before 43.
- Fact, November 2026: a [Windows filesystem escape](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-f2pq-268w-886c). A guest given one directory could reach any drive.
- Fact, 4 December 2026: two more criticals. For one, ["all ISAs are affected, including the Pulley interpreter"](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-grwg-pjfq-cww7). The other's advisory says ["no mitigation exists"](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-wpp4-fx5c-2pjv) and that code-size limits are not reliable. Both are fixed in 36.0.24, 48.0.11, 50.0.4 and 51.0.1.
- Fact: Pulley bytecode is [produced by a Cranelift backend](https://docs.wasmtime.dev/stability-platform-support.html).
- Inference (high): choosing Pulley removes the need for executable memory, but does not remove compiler bugs.

**wasmi**

- Fact: The project lists [three advisories in total](https://github.com/wasmi-labs/wasmi/security/advisories). They include a [use-after-free in linear memory](https://github.com/wasmi-labs/wasmi/security/advisories/GHSA-g4v2-cjqp-rfmq) (Dec 2025, possible code execution) and a [decoder bug](https://github.com/wasmi-labs/wasmi/security/advisories/GHSA-qrr7-2g7f-r9rg) in non-default builds (Nov 2026).
- Fact: It was [audited twice](https://raw.githubusercontent.com/wasmi-labs/wasmi/main/README.md), covering 0.31.0 and 0.36.0 to 0.38.0. Version 2.x is newer than both audits.
- Inference (medium): fewer advisories partly means less scrutiny. The better argument for wasmi is a smaller design with no code generator, not the count.

### Speed and resource limits

- Fact: Pulley is about [10 times slower than native code](https://docs.wasmtime.dev/examples-pulley.html).
- Fact: Zellij's switch cut plugin load from seconds to [single-digit milliseconds](https://github.com/zellij-org/zellij/pull/4449), shrank the binary, and slowed compute-heavy plugins slightly.
- Fact: Wasmtime offers [deterministic fuel and cheaper epoch interruption](https://docs.wasmtime.dev/examples-interrupting-wasm.html). wasmi has fuel. A December advisory showed fuel can be [undercounted in Wasmtime](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-pv4f-cfmc-gph7) (title only).
- Fact: Wasmtime does not treat [denial of service during compilation](https://docs.wasmtime.dev/security-what-is-considered-a-security-vulnerability.html) as a vulnerability.
- Inference (high): add a wall-clock kill at process level. Do not rely on fuel alone.

### Alternatives

| Option | For | Against | Verdict |
|---|---|---|---|
| Luau via `mlua` | Small, easy to write; Roblox runs [actively malicious code](https://luau.org/sandbox) on it | C++ and [not formally proven](https://luau.org/sandbox); `mlua` says it does [not provide absolute safety](https://raw.githubusercontent.com/mlua-rs/mlua/main/README.md) | Good runner-up for scripting |
| Embedded JS | Familiar to authors | Another C engine, unless compiled to WASM as [Figma did with QuickJS](https://www.figma.com/blog/an-update-on-plugin-security/) | Offer later as JS-in-WASM |
| Native libraries | Fast | Full process access; on macOS needs [library validation disabled](https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.security.cs.disable-library-validation), which triggers extra Gatekeeper checks | Reject |
| Separate process | OS-enforced; any language | Needs a different sandbox per OS | Use for transports and bridges, and *around* the WASM host |

- Fact: On Android, [`isolatedProcess`](https://developer.android.com/guide/topics/manifest/service-element) runs a service with "no permissions of its own", reachable only through the service API.
- Fact: On Linux, [Landlock](https://landlock.io/) lets an unprivileged process restrict itself.
- Inference (medium, not checked in vendor docs): macOS would use a sandboxed XPC helper and Windows an AppContainer.

## 2. Precedents: what failed and what worked

| System | Design | What happened | Lesson |
|---|---|---|---|
| Obsidian | Plugins [inherit the app's full access](https://obsidian.md/help/plugin-security) (snippet only) | April 2026: a [shared vault carried a configured Shell Commands plugin](https://www.elastic.co/security-labs/phantom-in-the-vault) that installed a RAT. In May it announced [declared access, scanning and verified authors](https://obsidian.md/blog/future-of-plugins/), with no mention of sandboxing | Synced plugin *configuration* can be code. Never let a space push or enable a client plugin |
| Zed | WASM on Wasmtime, plus a capability list | The shipped default grants [any command, any host, any npm package](https://raw.githubusercontent.com/zed-industries/zed/main/assets/settings/default.json) | A sandbox with wildcard grants is decoration |
| Zellij | wasmi plus [17 named permissions](https://zellij.dev/documentation/plugin-api-permissions.html) on request | `ReadPaneContents` and `WebAccess` are separate, but nothing in the docs bars holding both | Naming permissions is not flow control |
| Chrome MV3 | [No remotely hosted logic](https://developer.chrome.com/docs/webstore/program-policies/mv3-requirements), not even through an interpreter | Socket found [19 malicious extensions, five bought from legitimate authors](https://www.csoonline.com/article/4215792/trusted-chrome-edge-extensions-weaponized-in-supply-chain-campaign.html), activated by automatic update | Reviewing a release does not cover later owners |
| Open VSX | Open registry | GlassWorm: [extensions later updated to depend on malicious ones](https://socket.dev/blog/open-vsx-transitive-glassworm-campaign) (snippet only) | No transitive plugin dependencies |
| Figma | JS sandbox, then QuickJS in WASM | Escapes came from [guest and host objects sharing one VM](https://www.figma.com/blog/an-update-on-plugin-security/). Plugins also declare [allowed domains with public reasons](https://developers.figma.com/docs/plugins/making-network-requests/), enforced by CSP | Separate heaps; declare and enforce domains |
| Mattermost | Server plugins run as a [subprocess](https://docs.mattermost.com/developers/integrate/plugins/overview); web plugins run alongside app code | Boards plugin had [critical file-read flaws](https://cert.europa.eu/publications/security-advisories/2025-006/) in 2025 (snippet only) | A subprocess without an OS sandbox contains crashes, not attackers |
| Slack, Teams | Permission scopes | Researchers read messages [without holding the read permission](https://www.usenix.org/conference/usenixsecurity22/presentation/chen-yunang-experimental) | Check every path, not just the main API |
| Matrix widgets | iframe plus negotiated capabilities | A proposal warns of [excessive popups](https://git.sudo.is/matrix/matrix-doc/src/branch/travis/msc/widgets-re-exchange-caps/proposals/2974-widgets-re-exchange-capabilities.md) from piecemeal requests (snippet only) | Declare once, up front |
| Delta Chat webxdc | Web apps in chat, [no internet by specification](https://webxdc.org/docs/spec/messenger.html) | [WebRTC and DNS prefetch leaked](https://delta.chat/en/2023-05-22-webxdc-security); fixes took months | Best model to copy; worst UI technology to copy |

**Discord client mods.** I found malware that [patches the Discord client to steal tokens](https://isc.sans.edu/diary/26384) (snippet only). I found no confirmed case of a malicious plugin inside Vencord or BetterDiscord.

**Signal.** I found no official statement refusing *plugins*. What exists is Moxie Marlinspike's 2016 refusal of third-party clients: ["I'm not OK with LibreSignal using our servers"](https://github.com/LibreSignal/LibreSignal/issues/37).

## 3. Capability model

### Evidence on prompts

- Fact: In Felt et al. (2012), about [one in six participants noticed permissions](https://www2.eecs.berkeley.edu/Pubs/TechRpts/2012/EECS-2012-26.html) during an install, and 3% of survey respondents answered three comprehension questions correctly (snippet only). This predates runtime prompts.
- Fact: In a 36-person field study, at least 80% wanted to block [at least one request](https://www.usenix.org/conference/usenixsecurity15/technical-sessions/presentation/wijesekera), and overall participants wanted to block more than a third.
- Fact: In a 2026 survey of 374 people, only [41.7% correctly identified what messages a group chatbot could access](https://www.petsymposium.org/popets/2026/popets-2026-0016.pdf).
- Inference (high): people care, but do not read prompts. Defaults and structure must do the work.

### The rule: read or talk, never both

FlowFence is the closest academic precedent. It argues that permissions [do not limit use after access](https://www.usenix.org/conference/usenixsecurity16/technical-sessions/presentation/fernandes), makes apps declare flows, and blocks the rest. Its latency overhead in one app was 4.9%.

Proposed simplification (inference, medium confidence that it is usable, high that it is safer):

1. Each plugin instance is bound to **one conversation**, or to none.
2. Granting `message.read` marks the instance **confidential**. This is permanent for that instance.
3. A confidential instance has no network, clipboard write, file export or plugin-to-plugin messages.
4. It can write only to the same conversation. Those members can already read that content.
5. Its storage is encrypted and separate per conversation. Otherwise storage becomes a tunnel between chats.
6. Plugins that need network (translation, GIF search) use **user-selected input**: the user picks a message, sees exactly what leaves and where it goes, and confirms.
7. The host rejects any manifest that combines `message.read` with `net`. There is no "allow anyway" button in version 1.

### Side channels

| Channel | Example | Control |
|---|---|---|
| Link previews | AI agents leaked data [with zero clicks](https://www.promptarmor.com/resources/llm-data-exfiltration-via-url-previews-%28with-openclaw-example-and-test%29) because the messenger fetched a crafted URL | Never auto-fetch previews for plugin-authored content |
| Clicked links | Data hidden in a query string | Show the full URL and confirm, [as webxdc requires](https://webxdc.org/docs/spec/messenger.html); show plugin links as plain text |
| Remote images and fonts | An image URL carries data | Bundled or host-provided assets only |
| Outgoing messages | Text hidden in the user's own message | Same-conversation rule; show edits as a diff before sending |
| Timing and size | Send patterns seen on the network | Rate limits; cannot be fully closed |
| CPU side channels | [Bulk-memory Spectre leak](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-2w65-gj86-pqc2), where the guest has a precise timer | One process per trust domain, coarse clock, no key material in that process |

Residual risk: a malicious member of the same conversation can cooperate with a plugin. That person can already read the conversation, so the added harm is small.

## 4. Plugin UI and store rules

### UI

| | Declarative UI | Webview |
|---|---|---|
| Spoofing | Host controls layout, names and dialogs | Can imitate any screen inside its frame |
| Network leaks | No network path in the format | Needs constant hardening, as Delta Chat shows |
| Look and accessibility | Native on each OS | Extra work |
| Author freedom | Limited | High |

Inference (high): use declarative UI. Rules:

- Every plugin surface carries a host-drawn frame with the plugin's name.
- Plugins cannot draw over message headers, verification screens, permission dialogs or the composer's recipient line.
- Plugins cannot use reserved words or icons such as the lock or "verified".

### Google Play

- Fact: Apps [may not download executable code](https://support.google.com/googleplay/android-developer/answer/16559646) (dex, JAR, .so) from outside Play. The rule "does not apply to code that runs in a virtual machine or an interpreter where either provides indirect access to Android APIs".
- Fact: Interpreted code loaded at run time "must not allow potential violations of Google Play policies".
- Inference (medium): interpreted WASM with a narrow host API appears to fit the exception. JIT-compiled WASM is a weaker case. **I found no Google text or case that names WebAssembly.**

### F-Droid

- Fact: Apps must not download additional executable binaries such as add-ons [without explicit opt-in consent](https://f-droid.org/docs/Inclusion_Policy/), and must clearly say that F-Droid's checks are being bypassed.

### Android developer verification

- Fact: Since 30 September 2026, verification applies to [participating stores in Brazil, Indonesia, Singapore and Thailand](https://developer.android.com/developer-verification). Global expansion is planned for 2027.
- Fact: Unverified apps remain possible through an ["advanced flow"](https://android-developers.googleblog.com/2026/03/android-developer-verification.html) with a restart and a one-day wait. F-Droid signed an [open letter against the scheme](https://f-droid.org/en/2026/02/24/open-letter-opposing-developer-verification.html) (snippet only).
- Inference (high): this threatens an anonymous project more than any plugin rule does. Decide early who, if anyone, registers.

### macOS

- Fact: Notarisation is an [automated malware and signing scan, "not App Review"](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution). It requires the hardened runtime.
- Fact: JIT memory needs the [`allow-jit` entitlement](https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.security.cs.allow-jit). An interpreter does not (inference, high).

## 5. Supply chain without a central authority

### Building blocks

| Tool | Gives | Limits |
|---|---|---|
| [minisign](https://jedisct1.github.io/minisign/) | Simple offline signatures | No log or expiry. The current version signs with post-quantum SLH-DSA by default, which version 0.12 and earlier cannot verify |
| [TUF](https://theupdateframework.io/docs/security/) | Names and defends against rollback, freeze, mix-and-match and key compromise | Needs a repository operator. `rust-tuf` last released a [beta in May 2024](https://github.com/theupdateframework/rust-tuf/releases); [`tough`](https://github.com/awslabs/tough/releases) is active (Dec 2026) |
| [Sigstore Rekor v2](https://blog.sigstore.dev/rekor-v2-ga/) | Public log, cheaper to run, GA Oct 2025 | Witnessing was still "soon" in that post. [`sigstore-rs`](https://github.com/sigstore/sigstore-rs/releases) is at 0.16.0 |
| [Sigsum](https://www.sigsum.org/) | Logs key usage; designed to resist an attacker who holds the signing key, the log and a threshold of witnesses | Smaller ecosystem. Detects misuse, does not prevent it |
| [C2SP witness protocol](https://c2sp.org/tlog-witness) | Independent parties co-sign a log's state | Needs willing witnesses |

Inference (medium): **Sigsum-style logging with independent witnesses fits this project better than Sigstore**, because it uses plain keys. Sigstore's common flow relies on an external identity provider (general knowledge, not checked for this report).

### Proposed release rules (inference)

1. A plugin's identity is its **publisher key**, not its name. Names are local labels.
2. A release is accepted only with: publisher signature, content hash, log inclusion proof, witness co-signatures, and the source commit.
3. Installs are **pinned by hash**. Updates that keep the same key and the same or fewer permissions may be offered in one tap. A new key or new permission means a fresh install decision.
4. Delay non-urgent updates by several days so that others can notice trouble.
5. No plugin dependencies. Everything is bundled and logged.
6. Reproducible builds get a badge when independent rebuilders sign the same hash. F-Droid already [compares its rebuild with the upstream build](https://f-droid.org/en/docs/Reproducible_Builds/).

### Revocation

No one can force a global kill switch, and that is acceptable. Layer it instead:

- **Publisher:** signs "do not use version X". Clients stop it and tell the user.
- **Warning lists:** signed lists that users or spaces choose to follow. A default list ships with the app and can be removed.
- **Expiry:** metadata must be refreshed. Stale metadata causes a warning, not a shutdown, because people may be offline or censored.
- **Local:** one switch disables all plugins; a safe mode starts without them.

The host itself still needs fast security updates. A runtime escape cannot be fixed by plugin revocation.

## 6. Showing others what is installed

### Is listing client plugins a leak?

Yes (inference, high). A list can reveal language, disability aids, politics or work tools, and is a fingerprint across identities. It is also **unverifiable**, since a modified client can report anything. It gives false comfort, because the reader may also use screenshots or a second device.

### Remote attestation

- Fact: Play Integrity can say an app is the [unmodified Play-recognised binary](https://developer.android.com/google/play/integrity/overview) on a certified device. It is meant for a *backend server*, defaults to 10,000 requests a day, and Google sees the nonce in clear.
- Inference (high): it would exclude F-Droid builds, self-built apps and non-certified systems, and make Google part of every check. It attests the app, not which plugins run inside. macOS equivalents were not researched.
- Conclusion: do not use it. State plainly that a recipient's device cannot be verified.

### Who sees what

| Item | Its user | Conversation members | Space admins | Public |
|---|---|---|---|---|
| Client plugin, no egress | Yes | No | No | No |
| Client plugin that sent selected content outside | Yes, with a log | Optional tag on resulting messages, marked "self-reported" | No | No |
| Space bot or moderation plugin | Yes | **Always**: name, operator, what it receives, since when | Yes | Shown before joining |
| Bridge | Yes | **Always**: network, operator, where decryption happens | Yes | Shown before joining |
| Transport | Yes | No. It could reveal location or censorship circumvention | No | No |

This changes "every plugin must be visible to affected users" into a testable rule: **a member is affected when a new party receives plaintext or can change what they see.** Bots and bridges should be enforced cryptographically: they join as members with their own keys, so nobody can add one silently without a visible membership change. A person can still secretly forward messages from their own device. No protocol prevents that.

## 7. Space plugins

Inference throughout (medium):

- The space cannot verify code running on someone else's server. A bot's permissions are real only where data is **withheld from it**.
- Default mode: the bot receives **only messages addressed to it**. Discord follows this idea: without the message-content intent, [content fields arrive empty](https://docs.discord.com/developers/gateway/you-might-not-need-a-privileged-intent), with exceptions such as mentions (snippet only).
- "Reads everything" is a separate, louder type that needs admin approval and a notice to all members.
- Prefer **moderation rules that run on each member's device** using the client sandbox (word filters, rate limits, hash lists). No new party sees plaintext. The cost is that a modified client can ignore them.
- Moderation actions are signed and logged in the space.

## 8. Bridges

### Projects and licences

| Project | State | Licence |
|---|---|---|
| mautrix ([Signal](https://github.com/mautrix/signal), [WhatsApp](https://github.com/mautrix/whatsapp), [Telegram](https://github.com/mautrix/telegram), [Discord](https://github.com/mautrix/discord), [Meta](https://github.com/mautrix/meta)) | Active, releases in Dec 2026 | AGPL-3.0 |
| [matterbridge (42wim)](https://github.com/42wim/matterbridge) | Last release Jan 2023 | Apache-2.0 |
| [matterbridge-org fork](https://github.com/matterbridge-org/matterbridge) | Commits in Dec 2026, no releases | [AGPLv3 after relicensing](https://raw.githubusercontent.com/matterbridge-org/matterbridge/master/README.md) |
| [Slidge](https://codeberg.org/slidge/slidge) (XMPP, Python) | Active, Dec 2026 | AGPL-3.0 |
| [libsignal](https://github.com/signalapp/libsignal) | 0.110.0, Dec 2026 | AGPL-3.0 |
| [Beeper bridge-manager](https://github.com/beeper/bridge-manager) | 0.15.0, Jul 2026 | Apache-2.0 |

Inference (medium, not legal advice): if the app is not AGPL-compatible, bridges must be separate programs with a documented protocol. Choosing AGPL for the app removes most of that problem.

### Where the bridge runs

| | On-device | Self-hosted | Operator's server |
|---|---|---|---|
| Who can read bridged messages | Only you | Whoever controls that machine | The operator |
| Works while your device is off | No | Yes | Yes |
| Good for shared rooms | Poor | Good | Good |

- Fact: Beeper describes the server trade-off directly: ["you have to trust us with your access tokens and keys"](https://blog.beeper.com/2024/04/09/how-beeper-android-works/). With its on-device Signal bridge, only the user's phone can read the messages. Beeper now [recommends on-device connections](https://www.beeper.com/faq) (snippet only).
- Fact: mautrix's ["end-to-bridge encryption"](https://docs.mau.fi/bridges/general/end-to-bridge-encryption.html) hides content from the Matrix homeserver, not from the bridge. The name is honest and worth reusing.
- Fact: mautrix bridges are written in Go; running them on Android would mean packaging them as a library, the way [IPtProxy does for Go transports](https://github.com/tladesignz/IPtProxy) (second half is inference).

### Terms and ban risk

| Network | Written terms | Practical signal | Risk (inference) |
|---|---|---|---|
| Signal | Bars [unauthorised use and automated account creation](https://signal.org/legal/); says nothing on third-party clients | 2016 objection above. The mautrix bridge [links as a secondary device](https://docs.mau.fi/bridges/go/signal/authentication.html) | Medium: tolerated, not permitted |
| WhatsApp | Bars [reverse engineering and unauthorised software that works like the service](https://www.whatsapp.com/legal/terms-of-service) | mautrix: WhatsApp is ["known to ban accounts that are too suspicious"](https://docs.mau.fi/bridges/go/whatsapp/authentication.html); normal bridge use "shouldn't cause any bans". Some logins now need a passkey | High |
| Telegram | [Third-party clients are allowed](https://core.telegram.org/api/terms) with your own `api_id`. No defeating self-destruct or read status; sponsored messages required if channels are shown; no AI training | [New accounts on third-party clients look suspicious](https://docs.mau.fi/bridges/go/telegram/authentication.html) | Low to medium |
| Discord | Not verified (pages blocked automated reading) | Official bot API exists | Low with a bot, high with a user account |
| Matrix, XMPP, IRC | Open protocols | Server operators set local rules | Low |

Linking by QR code has a social cost too. Google reported [phishing that abuses Signal's linked devices](https://cloud.google.com/blog/topics/threat-intelligence/russia-targeting-signal-messenger) (snippet only). A bridge teaches users to scan such codes.

### Digital Markets Act

- Fact: WhatsApp third-party chats work in Europe. Group chats [began rolling out on 4 December 2026](https://about.fb.com/news/2026/12/messaging-interoperability-whatsapp-brings-group-messaging-to-third-party-chats-in-europe/), with Balsio (formerly BirdyChat) first.
- Fact: Partners must match WhatsApp's encryption level, using the [Signal Protocol or a proven equivalent](https://engineering.fb.com/2024/03/06/security/whatsapp-messenger-messaging-interoperability-eu/), and sign a reference offer. Detailed documents are [shared under NDA](https://developers.facebook.com/m/messaging-interoperability/). Users on both sides must be in Europe.
- Fact: Under that design the third party vouches for its users' identity and hosts their media.
- Inference (high): this suits a company, not a project without an operator. The NDA conflicts with full transparency. Possible later through a separate legal entity.
- Fact: The IETF's open alternative, MIMI, is [still at draft stage](https://datatracker.ietf.org/wg/mimi/documents/), with protocol draft 07 dated 2 November 2026 and no RFC. Its message-content draft is useful reading when designing our message format.

### Identity and loss of encryption

Rules (inference, high confidence on the need, medium on the wording):

- A bridged person is a **distinct identity type**: `alice via WhatsApp, relayed by @operator`. It never gets a verified badge and never merges automatically with a native contact.
- The bridge signs what it relays. The interface says "relayed", not "sent by Alice", because a bridge can forge messages.
- Matrix shows why this needs planning. A merged proposal says clients [should not send keys to devices that are not cross-signed, nor display their messages](https://raw.githubusercontent.com/matrix-org/matrix-spec-proposals/main/proposals/4153-invisible-crypto.md). Element planned to enforce this in April 2026 and has [since postponed it](https://element.io/blog/verifying-your-devices-is-becoming-mandatory-2/). Bridges need a first-class identity from day one.
- The indicator is permanent and precise: "Encrypted to the bridge run by X. X can read this. Then: Telegram cloud chat." No lock icon.
- Adding a bridge to an existing private conversation **creates a new conversation**. Old history never becomes readable to the bridge.

### Feature mapping

- Fact: mautrix-signal handles media, edits, reactions, deletions, polls and receipts in both directions with small gaps, and [disappearing messages from Signal](https://raw.githubusercontent.com/mautrix/signal/main/ROADMAP.md). mautrix-telegram lists [secret chats as not supported](https://raw.githubusercontent.com/mautrix/telegram/main/ROADMAP.md).
- Inference: each bridge publishes a machine-readable feature table, and the composer adapts *before* sending. For example: "Edits do not reach IRC."
- Disappearing messages: if the other side cannot honour the timer, block the send or ask once. Never drop the timer silently. The bridge must delete its own copies as well.
- Media passes through the bridge in plaintext. Re-encrypt it on output, strip metadata by default and keep no cache.

## 9. Transport plugins

- Fact: Tor pluggable transports are [separate sub-processes](https://spec.torproject.org/pt-spec/) that transform traffic. The parent passes settings in [`TOR_PT_*` environment variables](https://spec.torproject.org/pt-spec/ipc.html). The child answers on stdout (`VERSION`, `CMETHOD name socks5 address:port`, `CMETHODS DONE`, `LOG`, `STATUS`), and traffic flows through a local SOCKS proxy.
- Fact: The IPC page contains nothing about sandboxing or trust. It defines a process boundary, not a security boundary.
- Fact: Arti, Tor in Rust, manages these through [`tor-ptmgr`](https://gitlab.torproject.org/tpo/core/arti/-/blob/main/crates/tor-ptmgr/README.md), whose README calls its APIs "quite tor-specific".
- Fact: Since Android 10, apps [cannot run downloaded binaries](https://developer.android.com/about/versions/10/behavior-changes-10) from their home directory. IPtProxy therefore ships several Go transports [as one library](https://github.com/tladesignz/IPtProxy).

**Can the pattern be reused? Yes, with changes** (inference, high):

| Keep | Change |
|---|---|
| Separate process, any language | Add an OS sandbox per platform |
| Version negotiation and ignoring unknown keywords | Use inherited sockets instead of an open localhost port, which any local program may reach |
| Simple text control channel, easy to test | Add a **datagram mode** with MTU, delay, cost and duty-cycle hints. SOCKS streams do not suit LoRa or mixnets |
| Status messages | Let the transport declare what it hides: IP, timing, nothing |

"Sees only ciphertext" is not "harmless". A transport sees peers' addresses, sizes and timing. It can drop or delay traffic, or bypass Tor. Pad and encrypt before handing data over, use opaque per-hop identifiers, and never fall back to a weaker transport without asking.

On Android, transports are compiled into the app in version 1. User-installed transports are desktop only.

## 10. Limits of this research

- No primary source on Google Play and WebAssembly, for or against.
- wasmi's lack of Component Model support is inferred from its README not mentioning it.
- No measurements of binary size, memory or battery. These need a spike on a real mid-range Android phone.
- Discord's terms and two help pages could not be opened. Signal's support site also blocked reading.
- No reliable ban rates for any network. Bridge authors' notes are the best evidence found, and they have an interest in the topic.
- Items marked "snippet only" come from search extracts, not the opened page.
- Windows AppContainer and macOS XPC sandboxing were not checked in vendor documentation.
- The Android limited-distribution device cap differs between Google pages ([20](https://android-developers.googleblog.com/2026/03/android-developer-verification.html) and [50](https://developer.android.com/developer-verification)).

## Recommendation

### Isolation per type

| Type | Runs as | Sees plaintext | Network | Confidence |
|---|---|---|---|---|
| Client plugin | WASM on **wasmi**, in a process with no OS permissions | Granted conversation only | Never together with reading | High on the process, medium on wasmi |
| Space plugin: rules | Same as client plugin, on each member's device | Yes, locally | No | Medium |
| Space plugin: bot | Ordinary **member with its own keys**, run by a named operator | Only what is addressed to it, by default | Yes, beyond our control | High |
| Transport | Separate native process on desktop; compiled in on Android | No | Yes, that is its job | High |
| Bridge | Separate process: on-device for personal accounts, self-hosted for shared rooms | Yes | Only its own network and our core | High |

Keep keys and the message database in the core process only. Hide the engine behind a small Rust trait, and run one conformance suite against wasmi and Wasmtime/Pulley so that switching stays possible.

### Should the four types share one host?

**No.** Share the control plane: manifest format, signing and logging, permission vocabulary, install and update flow, and one "What can see my messages?" screen. Keep execution apart. Transports need network and must never see plaintext; client plugins are the reverse. One host would hold both powers, so a single escape would join them.

### Permission sketch

| Permission | Meaning | Notes |
|---|---|---|
| `message.read.selected` | Content the user picks, once | Default choice |
| `message.read.conversation` | One conversation, from now on | Marks the instance confidential |
| `message.read.history` | Older messages in that conversation | Separate grant |
| `message.draft.edit` | Propose a change to the draft | User sees a diff |
| `message.send` | Send in the same conversation | Rate-limited, labelled |
| `message.render` | Display a content type (poll, code) | Declarative UI only |
| `ui.panel`, `ui.command` | Panel or slash command | Host-drawn frame |
| `storage.conversation`, `storage.plugin` | Encrypted, with quota | `storage.plugin` not available to confidential instances |
| `net.https:<exact host>` | Named hosts only; no wildcards | **Conflicts with every `message.read.*`** except confirmed `selected` |
| `space.moderate:<action>` | Delete, mute, ban | Space plugins; signed log |
| `transport.link` | Send and receive opaque packets | Transports only |
| `bridge.endpoint:<network>` | Act as a labelled bridge | Bridges only |

**Never available:** keys, contact list export, other plugins, raw sockets, process launch, clipboard read, background location, identity or verification screens, installing other plugins.

### Leave out of version 1

- Webview UI, JIT, native in-process plugins, and any marketplace with rankings.
- Network access for plugins that read messages, including "advanced" overrides.
- Downloadable plugins in the Google Play build, until Google's position is clear. Ship reviewed plugins inside the app there.
- User-installed transports on Android.
- WhatsApp and Signal bridges as official, default features. Start with **Matrix or IRC**, then Telegram.
- DMA interoperability, remote attestation, and showing client plugins to contacts.

### Suggested order

1. Manifest, permission checker and the confidentiality rule as pure Rust with property tests. No runtime needed.
2. wasmi host in an isolated process on Linux and Android. Measure size, start time and memory.
3. Two sample plugins: a message renderer and a local slash command.
4. Built-in Tor transport behind the new transport interface, then a fake lossy link that stands in for LoRa.
5. One bridge as a separate process, with the full labelling.

Tests to require from the start: a set of plugins that *try* to leak through every channel in section 3; fuzzing of the host interface; update tests for rollback, freeze, key change and permission growth; and end-to-end checks that bridge and bot labels cannot be hidden.

### Alternatives considered

- **Wasmtime with Pulley or AOT:** better tooling and typed interfaces. Choose it if the Component Model matters more than a smaller attack surface. Use LTS releases ([every twelfth version, 24 months of support](https://docs.wasmtime.dev/stability-release.html)) and be ready to patch within days.
- **Extism:** quickest start, but adds a layer whose Wasmtime version trails upstream.
- **Luau:** pleasant for small scripts; weaker language choice for authors.
- **No client plugins in version 1**, only bots, bridges and built-in transports. This is the safest option and a serious one. It delays the largest risk while the core protocol is young.

### Open questions for you

1. Will the project accept a legal identity for Google verification and Apple notarisation? Both affect "ungovernable".
2. Is AGPL acceptable for the app? It decides how closely bridges can be integrated.
3. May a space *require* a client-side moderation plugin, or only suggest it?
4. Should members be able to refuse a bridge, by vote or by leaving with their history kept private?
5. Who would run the first log witnesses? At least three independent parties are needed for the claim to mean much (inference).

## Sources

**Runtimes**
- Wasmtime: https://docs.wasmtime.dev/stability-tiers.html · https://docs.wasmtime.dev/stability-platform-support.html · https://docs.wasmtime.dev/stability-release.html · https://docs.wasmtime.dev/security.html · https://docs.wasmtime.dev/security-what-is-considered-a-security-vulnerability.html · https://docs.wasmtime.dev/examples-pulley.html · https://docs.wasmtime.dev/examples-interrupting-wasm.html
- Advisories: https://github.com/bytecodealliance/wasmtime/security/advisories · https://rustsec.org/packages/wasmtime.html · https://bytecodealliance.org/articles/wasmtime-security-advisories · https://github.com/wasmi-labs/wasmi/security/advisories
- wasmi: https://github.com/wasmi-labs/wasmi · Extism: https://extism.org/docs/concepts/manifest/ · Zellij change: https://github.com/zellij-org/zellij/pull/4449
- WASI: https://bytecodealliance.org/articles/WASI-0.3 · https://wasi.dev/releases/wasi-p3 · https://bytecodealliance.org/articles/the-road-to-component-model-1-0
- Luau and mlua: https://luau.org/sandbox · https://github.com/mlua-rs/mlua · Landlock: https://landlock.io/

**Precedents and incidents**
- Obsidian: https://obsidian.md/help/plugin-security · https://obsidian.md/blog/future-of-plugins/ · https://www.elastic.co/security-labs/phantom-in-the-vault
- Zed: https://zed.dev/docs/extensions/capabilities · Zellij: https://zellij.dev/documentation/plugin-api-permissions.html
- Figma: https://www.figma.com/blog/an-update-on-plugin-security/ · https://developers.figma.com/docs/plugins/making-network-requests/
- Chrome: https://developer.chrome.com/docs/webstore/program-policies/mv3-requirements · https://www.csoonline.com/article/4215792/trusted-chrome-edge-extensions-weaponized-in-supply-chain-campaign.html
- Open VSX: https://socket.dev/blog/open-vsx-transitive-glassworm-campaign · Mattermost: https://docs.mattermost.com/developers/integrate/plugins/overview · https://cert.europa.eu/publications/security-advisories/2025-006/
- Delta Chat and webxdc: https://delta.chat/en/2023-05-22-webxdc-security · https://webxdc.org/docs/spec/messenger.html · audit report: https://public.opentech.fund/documents/XDC-01-report_2_1.pdf (not opened)
- Discord malware: https://isc.sans.edu/diary/26384 · LibreSignal: https://github.com/LibreSignal/LibreSignal/issues/37
- Link previews: https://www.promptarmor.com/resources/llm-data-exfiltration-via-url-previews-%28with-openclaw-example-and-test%29

**Papers**
- Felt et al. 2012: https://www2.eecs.berkeley.edu/Pubs/TechRpts/2012/EECS-2012-26.html
- Wijesekera et al. 2015: https://www.usenix.org/conference/usenixsecurity15/technical-sessions/presentation/wijesekera
- FlowFence 2016: https://www.usenix.org/conference/usenixsecurity16/technical-sessions/presentation/fernandes
- Chen et al. 2022: https://www.usenix.org/conference/usenixsecurity22/presentation/chen-yunang-experimental
- Chou et al. 2026: https://www.petsymposium.org/popets/2026/popets-2026-0016.pdf

**Platform rules**
- Google Play: https://support.google.com/googleplay/android-developer/answer/16559646 · https://developer.android.com/google/play/integrity/overview
- Android: https://developer.android.com/developer-verification · https://android-developers.googleblog.com/2026/03/android-developer-verification.html · https://developer.android.com/guide/topics/manifest/service-element · https://developer.android.com/about/versions/10/behavior-changes-10
- F-Droid: https://f-droid.org/docs/Inclusion_Policy/ · https://f-droid.org/en/docs/Reproducible_Builds/ · https://f-droid.org/en/2026/02/24/open-letter-opposing-developer-verification.html
- Apple: https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution · https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.security.cs.allow-jit · https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.security.cs.disable-library-validation

**Supply chain**
- https://theupdateframework.io/docs/security/ · https://blog.sigstore.dev/rekor-v2-ga/ · https://www.sigsum.org/ · https://c2sp.org/tlog-witness · https://jedisct1.github.io/minisign/

**Bridges and transports**
- mautrix: https://docs.mau.fi/bridges/general/end-to-bridge-encryption.html · https://docs.mau.fi/bridges/go/signal/authentication.html · https://docs.mau.fi/bridges/go/whatsapp/authentication.html · https://docs.mau.fi/bridges/go/telegram/authentication.html
- Beeper: https://blog.beeper.com/2024/04/09/how-beeper-android-works/ · https://www.beeper.com/faq · https://developers.beeper.com/bridges/self-hosting
- Terms: https://signal.org/legal/ · https://www.whatsapp.com/legal/terms-of-service · https://core.telegram.org/api/terms
- DMA: https://about.fb.com/news/2026/12/messaging-interoperability-whatsapp-brings-group-messaging-to-third-party-chats-in-europe/ · https://engineering.fb.com/2024/03/06/security/whatsapp-messenger-messaging-interoperability-eu/ · https://developers.facebook.com/m/messaging-interoperability/
- Matrix: https://github.com/matrix-org/matrix-spec-proposals/blob/main/proposals/4153-invisible-crypto.md · https://element.io/blog/verifying-your-devices-is-becoming-mandatory-2/ · MIMI: https://datatracker.ietf.org/wg/mimi/documents/
- Tor: https://spec.torproject.org/pt-spec/ · https://spec.torproject.org/pt-spec/ipc.html · https://gitlab.torproject.org/tpo/core/arti · https://github.com/tladesignz/IPtProxy

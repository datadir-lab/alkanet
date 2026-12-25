# Rune, dependency ownership and AGPL notes

Date: 2026-12-25. Rune was read at `fe9b5cfd` (2026-12-23), not built or run on a device.

The design that uses these findings is in
[the architecture spec](../specs/2026-12-25-architecture-design.md), which takes precedence if the two
differ.

## Rune: findings

| Topic | Finding |
|---|---|
| Licence | MIT, compatible with an AGPL app |
| Maturity | Created October 2026, no releases; consumers pin a `dev` revision |
| Platforms | macOS, Windows, Linux, iOS, Android and web, according to its README |
| Android | Small Kotlin host over JNI. Documents soft keyboard input, TalkBack, Keystore, biometrics and `FLAG_SECURE` |
| Agent testing | Headless PNG rendering, element tree dump and scripted input |
| Dependencies | Lockfile has 319 packages: 175 from crates.io, 1 from git, the rest its own |
| Patches | Current Rune needs no `[patch.crates-io]`. |
| Themes | Semantic tokens, JSON themes, and typed token extensions for other crates |
| Contributions | No pull requests; issues only |

This replaces the UI ranking in `07-rust-engineering.md`, which did not evaluate Rune.

### Rune risks and rules

1. **It contains networking code.** There is an HTTP crate, an updater and remote media streaming.
   Any of these could go around Tor. UI crates get bytes from the host and never a URL to load. Ban
   the HTTP and updater crates from app builds and test for unexpected sockets.
2. **It has developer tooling**, including an inspection socket. Release builds use
   `default-features = false` without `devtools` or `tooling`, and a test checks the feature graph.
3. **Agents must not send it security reports.** Its `SECURITY.md` rejects AI-generated reports and
   says they lead to an automatic ban. A human must investigate and write any report.
4. **It changes quickly.** Pin one revision, mirror it, and update only through a change that runs
   visual tests.
5. **Background delivery on Android is ours to build.** Its Android guide describes no background
   messaging service.
6. **Image and font decoding is attack surface.** Decode untrusted media in a restricted process
   where the platform allows it.

Still to test on devices: Android keyboard input in several languages, TalkBack, battery and size.

## Owning the supply chain

"No outside code in core" is reachable, but the method matters most for cryptography. Rewriting
audited cryptography from scratch would **increase** risk.

| Stage | Meaning |
|---|---|
| 0 | Pinned, reviewed dependencies with a seven-day delay |
| 1 | `core/` (except cryptography) has zero outside crates |
| 2 | Cryptographic source is imported into the repository with its history, licence, test vectors and a record of upstream fixes |
| 3 | Imported code is reduced to what is used; each change is tested against upstream and reviewed |
| 4 | Core and crypto build offline with no outside crates |

- A **ratchet check** records the number of outside crates per layer, and it can only go down.
- Imported code still needs security updates. Someone must track upstream advisories.
- Tor, storage and Rune sit outside core. Arti is a large dependency tree, and replacing it is not a
  realistic goal. Mirror and pin it instead.
- The Rust compiler, standard library and operating systems remain trusted.

## AGPL consequences

- Anyone building on the SDK by linking it generally has to use compatible terms.
- MIT and Apache-2.0 code, including Rune, can be included.
- Packs are data and can have their own licences. The manifest records which.
- Whether sandboxed plugins may use other licences should be stated explicitly. Get legal advice on
  the wording.
- Apple's App Store terms have historically conflicted with GPL-family licences. Consider this
  before accepting outside contributions if iOS is planned.

## Working safely with an agent swarm

- The agent that writes a security test is not the one that implements the code.
- Changes to guardrails, test vectors, cryptography or CI go in their own change and need owner
  approval.
- Each crate has a small public API, so agents can work in parallel in separate worktrees.
- Agents can check UI work with Rune's headless mode.
- Passing tests is not a security audit. An outside cryptographer is still needed before release.

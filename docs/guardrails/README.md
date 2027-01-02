# Guardrails

What is enforced today, and by which check. A test keeps this list complete.
The rules themselves, by topic, are in the guides beside this file; `AGENTS.md` routes to them.

| Rule | Decision | Check |
|---|---|---|
| Accepted decisions have tests | ADR-0001 | `tests/architecture/tests/decisions.rs` |
| Hooks and CI run the same gate | ADR-0002 | `tests/architecture/tests/repository.rs` |
| Every crate is AGPL-3.0-or-later | ADR-0003 | `tests/architecture/tests/repository.rs` |
| Licence permissions are published and named in every source file | ADR-0010 | `tests/architecture/tests/repository.rs` |
| Every commit is signed off by its author | ADR-0010 | `cargo xtask check-pr` |
| CI actions are locked to commits | ADR-0005 | `tests/architecture/tests/repository.rs`, `gh actions-lock` |
| Vertical slices and their dependencies | ADR-0006 | `tests/architecture/tests/slices.rs` |
| Slice READMEs share one format | ADR-0006 | `tests/architecture/tests/slices.rs` |
| `core` is built without the standard library | ADR-0011 | `tests/architecture/tests/boundaries.rs`, the compiler |
| Crates that carry messages cannot reach keys, contacts or chats | ADR-0012 | `tests/architecture/tests/boundaries.rs` |
| Messages wait instead of using a weaker route | ADR-0013 | `tests/architecture/tests/boundaries.rs`, which requires tests in `src/routes/core` |
| Bridges are kept apart from transports | ADR-0014 | `tests/architecture/tests/boundaries.rs` |
| Cryptographic crates are used only in `src/crypto` | ADR-0016 | `tests/architecture/tests/boundaries.rs` |
| Secrets cannot be copied, compared or printed, and are erased when dropped | ADR-0063 | `tests/architecture/tests/secrets.rs`, which requires tests in `src/crypto/core`, the compiler |
| Tests wait for conditions, never a fixed time | ADR-0017 | `tests/architecture/tests/quality.rs` |
| Rune is used only in `ui` parts and apps, without developer tools | ADR-0018 | `tests/architecture/tests/boundaries.rs` |
| Android builds have no network code, developer tools or inspection socket | ADR-0018 | `tests/architecture/tests/phones.rs`, `cargo xtask android` |
| Plugins use only the plugin SDK, and the app uses no plugin | ADR-0019 | `tests/architecture/tests/plugins.rs` |
| Only the plugin SDK, test kit and template have a permissive licence | ADR-0020 | `tests/architecture/tests/plugins.rs` |
| Only the disk adapter touches files, and what it writes is sealed | ADR-0021 | `tests/architecture/tests/boundaries.rs`, tests in `src/messaging/adapters/disk` |
| Every known attack names its tests, its issue, or why it is not solved | ADR-0023 | `tests/architecture/tests/threats.rs` |
| Account signatures need both methods | ADR-0024 | `tests/architecture/tests/boundaries.rs`, which requires tests in `src/crypto/adapters/signal` |
| People check each other's accounts when they meet | ADR-0025 | `tests/architecture/tests/boundaries.rs`, which requires tests in `src/messaging/core` |
| Nobody becomes a contact or gets an answer before a person agrees | ADR-0030 | `tests/architecture/tests/boundaries.rs`, which requires tests in `src/messaging/core` |
| Nothing makes a contact look checked except the right code | ADR-0031 | `tests/architecture/tests/boundaries.rs`, which requires tests in `src/messaging/core` |
| Receipts do not tell when we are there | ADR-0032 | `tests/architecture/tests/boundaries.rs`, which requires tests in `src/messaging/core` |
| Texts of screens can be translated | ADR-0034 | `tests/architecture/tests/screens.rs`, a test in `src/apps/desktop` |
| Forms use the one field that explains what is wrong | ADR-0035 | `tests/architecture/tests/screens.rs` |
| Checks say how long they take, stay below five minutes, and test what a change can break | ADR-0033 | `cargo xtask gate`, `tests/architecture/tests/repository.rs`, tests in `xtask` |
| The push hook runs the fast checks and the secret scan, skips what passed on the same files, and uses a fixed number of cores; CI runs every check | ADR-0074 | `tests/architecture/tests/repository.rs`, tests in `xtask` |
| A test program that hangs is stopped after six minutes and named; the test relay cannot block or stop | ADR-0060 | `tests/architecture/tests/repository.rs`, tests in `xtask` and `src/apps/desktop` |
| An introduction needs both people, and is no check | ADR-0037 | `tests/architecture/tests/meeting.rs`, which requires tests in `src/messaging/core` |
| A public address leads only to its owner, and lets nobody in | ADR-0038 | `tests/architecture/tests/meeting.rs`, which requires tests in `src` |
| Nobody learns our name unless we choose it | ADR-0036 | `tests/architecture/tests/meeting.rs`, which requires tests in `src/messaging/core` |
| Warnings stay visible in a chat, and reading is told to nobody | ADR-0039 | `tests/architecture/tests/screens.rs`, which requires tests in `src/` |
| Pictures are part of the chat, and strangers cannot send any | ADR-0040 | `tests/architecture/tests/meeting.rs`, which requires tests in `src/messaging/core` |
| Only what describes a picture is in memory; its pieces are read from the store when needed | ADR-0054 | `tests/architecture/tests/meeting.rs`, which requires tests in `src` |
| Pictures are decoded in their own program, and hidden data is removed | ADR-0041 | `tests/architecture/tests/pictures.rs` |
| On Linux, the program that decodes pictures has no files, no network and a memory limit | ADR-0055 | `tests/architecture/tests/pictures.rs`, which requires tests in `src/pictures/adapters/helper` and `src/apps/desktop` |
| On Windows, the program that decodes pictures starts in a job and an AppContainer; only its cage crate has `unsafe` code | ADR-0061 | `tests/architecture/tests/pictures.rs`, which requires tests in `src/pictures/adapters/helper` and `src/apps/desktop` |
| On macOS, the program that decodes pictures runs in a sandbox without files, network or programs, and the app watches its memory | ADR-0058 | `tests/architecture/tests/pictures.rs`, which requires tests in `src/pictures/adapters/helper` and `src/apps/desktop` |
| Our picture goes only to contacts we choose; theirs is checked before it is decoded | ADR-0062 | `tests/architecture/tests/meeting.rs`, which requires tests in `src` |
| Decoders of untrusted bytes are fuzzed with a dated nightly, and their checks run on every pull request | ADR-0064 | `tests/architecture/tests/fuzzing.rs`, `cargo test --package fuzz-checks` |
| The size of a voice message says only how long it is, and one place uses the microphone | ADR-0042 | `tests/architecture/tests/voice.rs` |
| Only authors change or delete their messages, and a reaction is no text | ADR-0043 | `tests/architecture/tests/notes.rs` |
| Nobody is told how we search and sort our chats | ADR-0044 | `tests/architecture/tests/order.rs` |
| Nobody can make the messages of another person stay longer | ADR-0045 | `tests/architecture/tests/fading.rs` |
| What opens once is erased before it is shown | ADR-0046 | `tests/architecture/tests/once.rs` |
| Forwarding does not say from whom | ADR-0047 | `tests/architecture/tests/forwarding.rs` |
| No map is asked about a place, and contacts are asked before they are shared | ADR-0048 | `tests/architecture/tests/sharing.rs` |
| A locked app has no keys and no chats in use | ADR-0049 | `tests/architecture/tests/locking.rs` |
| A new passphrase gives every chat a new key | ADR-0059 | `tests/architecture/tests/passphrase.rs` |
| The window stays out of screenshots on Windows and macOS until the person allows them | ADR-0065 | `tests/architecture/tests/locking.rs`, which requires tests in `src` |
| The keychain of the computer can open the chats when the app starts, never after a lock; only its adapter reaches the keychain | ADR-0070 | `tests/architecture/tests/keychain.rs`, `tests/architecture/tests/locking.rs` |
| Private mode uses only Tor, and only onion relays | ADR-0026 | `tests/architecture/tests/boundaries.rs`, which requires tests in `src/routes` and `tests/e2e` |
| Requests to relays are encrypted to the key of the relay | ADR-0027 | `tests/architecture/tests/boundaries.rs`, which requires tests in `src/crypto/adapters/signal` and `tests/e2e` |
| Private mode is tested with the official Tor program | ADR-0028 | `tests/architecture/tests/boundaries.rs`, which requires tests in `tests/tor` |
| No native program is started except the pinned Tor, and the app itself to decode a picture | ADR-0029 | `tests/architecture/tests/plugins.rs`, `cargo xtask tor-release` |
| Limits on file size and complexity | ADR-0007 | `tests/architecture/tests/quality.rs`, Clippy |
| Pull requests carry the milestone of a linked issue | ADR-0015 | `tests/architecture/tests/quality.rs`, `cargo xtask check-pr` |
| SBOM and vulnerability scans | ADR-0008 | `tests/architecture/tests/quality.rs`, `cargo-deny`, `syft`, `grype` |
| Pull request format, linked issues and assignee | ADR-0009 | `tests/architecture/tests/quality.rs`, `cargo xtask check-pr` |
| Linked issues say what kind they are | | `cargo xtask check-pr` |
| Changes to `main` need a pull request with passing checks | | GitHub ruleset `main` |
| No `unsafe` code | | Workspace lint |
| Commits and titles follow the shared convention, proven by the shared cases; CI checks every commit of a pull request and what lands on `main` | ADR-0050 | `tests/architecture/tests/commits.rs`, `cargo xtask commit-msg`, `cargo xtask check-pr`, `cargo xtask check-main` |
| Agent setup lives in the repository, and `AGENTS.md` routes to these guides | ADR-0051 | `tests/architecture/tests/agents.rs`, `scripts/guardrails/agent-config-check.py` |
| `AGENTS.md`, guides and scripts have size limits, with a baseline that only shrinks | ADR-0052 | `tests/architecture/tests/sizes.rs` |
| The toolchain is pinned to an exact version | ADR-0053 | `tests/architecture/tests/toolchain.rs`, `cargo xtask toolchain` |
| Groups have at most 20 members and send one copy to each; no group protocol before measurements | ADR-0056 | `tests/architecture/tests/groups.rs`, which requires tests in `src/groups` once it exists |
| Looks slow down while a mailbox is empty; only an envelope in that mailbox speeds it up, and private pauses vary by chance | ADR-0057 | `tests/e2e/tests/looking.rs` |
| A new account can start from an invite, at its relay, and a bad invite leaves no account | ADR-0067 | `tests/architecture/tests/joining.rs`, which requires tests in `src/apps/desktop` and `tests/e2e` |
| Only allowed contacts can ring, ringing says nothing, call frames have one size and pace, and calls use only Tor | ADR-0069 | `tests/architecture/tests/calls.rs` |
| The driver sleeps until the client next has work, between 50 ms and 30 s; a command, an answer or the drop wakes it at once | ADR-0071 | `tests/e2e/tests/sleeping.rs` |
| A device that runs twice is noticed by numbered events; a fork blocks the contact's chat until the person unblocks it | ADR-0072 | `tests/architecture/tests/chains.rs` |
| Every ADR has a valid status on line 3 and is in the index; architecture tests are neither empty nor ignored | ADR-0001 | `tests/architecture/tests/decisions.rs` |
| Dependency licences and sources | | `cargo-deny`, configured in `deny.toml` |
| Workflows are valid and safe | | `actionlint`, `zizmor` |
| No secrets in history | | `gitleaks` |

Rules about slices are tested on examples until `src/` has its first crate.

## Planned

These start with the first crate they apply to: outside crates in `core` only decrease, cryptographic code lives in one place, and the UI opens no network connections.

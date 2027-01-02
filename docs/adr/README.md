# Architecture decision records

An ADR explains a decision that would be hard to reverse. Name files `NNNN-kebab-title.md`.

- Once accepted, an ADR is replaced by a newer one, not rewritten.
- An accepted ADR names the test that enforces it, and that test file cites the ADR.
- If a machine cannot check it, write `review only` and a reason.
- Add every accepted ADR to the [guardrails](../guardrails/README.md), and every ADR to the index below.
- Line 3 is the status: `Proposed`, `Accepted` or `Superseded by ADR-NNNN`.

## Template

```markdown
# NNNN. Title

- **Status:** Proposed | Accepted | Superseded by ADR-NNNN
- **Date:** YYYY-MM-DD
- **Enforced by:** `test_name`

## Context
## Decision
## Consequences
## Alternatives
```

## Index

A test keeps this list complete.

| ADR | Decision | Status |
|---|---|---|
| [0001](0001-decisions-are-enforced-by-tests.md) | Decisions are enforced by tests | Accepted |
| [0002](0002-one-gate-for-hooks-and-ci.md) | One gate for hooks and CI | Accepted |
| [0003](0003-agpl-licence.md) | AGPL-3.0-or-later | Accepted |
| [0004](0004-pinned-ci-actions.md) | CI actions are pinned by commit | Superseded by ADR-0005 |
| [0005](0005-workflow-lockfile.md) | Workflow actions are locked | Accepted |
| [0006](0006-vertical-slices.md) | Code is organised in vertical slices | Accepted |
| [0007](0007-small-simple-code.md) | Code stays small and simple | Accepted |
| [0008](0008-sbom-and-vulnerability-scans.md) | Dependencies are listed and scanned | Accepted |
| [0009](0009-pull-request-format.md) | Pull requests follow one format | Accepted |
| [0010](0010-licence-permissions-and-contributions.md) | Licence permissions and contributions | Accepted |
| [0011](0011-core-does-no-io.md) | `core` does no I/O | Accepted |
| [0012](0012-three-message-layers.md) | Messages have three layers | Accepted |
| [0013](0013-messages-wait.md) | Messages wait instead of using a weaker route | Accepted |
| [0014](0014-transports-and-bridges.md) | Transports and bridges are different things | Accepted |
| [0015](0015-pull-requests-carry-a-milestone.md) | Pull requests carry a milestone | Accepted |
| [0016](0016-signal-library-for-chats.md) | Signal's library encrypts one-to-one chats | Accepted |
| [0017](0017-test-beds.md) | Behaviour is tested in a simulated world first | Accepted |
| [0018](0018-rune-draws-the-screens.md) | Rune draws the screens | Accepted |
| [0019](0019-all-plugins-run-in-one-sandbox.md) | All plugins run in one sandbox | Accepted |
| [0020](0020-plugin-sdk-licence.md) | The plugin SDK has a permissive licence | Accepted |
| [0021](0021-saved-data-is-sealed.md) | Saved data is sealed, with one key for each chat | Accepted |
| [0022](0022-one-account-separate-devices.md) | One account, with separate keys on each device | Proposed |
| [0023](0023-attacks-are-listed-and-tested.md) | Every known attack is listed, and tested or admitted | Accepted |
| [0024](0024-two-signatures-for-accounts.md) | Accounts sign with two methods, and both count | Accepted |
| [0025](0025-people-sign-how-they-met.md) | Contacts are accounts, and both sides sign how they met | Accepted |
| [0026](0026-tor-only-to-onion-relays.md) | Private mode reaches relays only as onion services, through a separate Tor | Accepted |
| [0027](0027-requests-to-relays-are-encrypted.md) | Requests to relays are encrypted to the relay's key | Accepted |
| [0028](0028-private-mode-is-tested-with-the-real-tor.md) | Private mode is tested with the real Tor, on a private network | Accepted |
| [0029](0029-the-tor-plugin-brings-a-pinned-program.md) | The Tor plugin brings a pinned native program | Accepted |
| [0030](0030-people-agree-before-they-are-contacts.md) | People agree before they are contacts, and names prove nothing | Accepted |
| [0031](0031-people-compare-codes-step-by-step.md) | People compare codes step by step, and nothing can be confirmed without one | Accepted |
| [0032](0032-receipts-say-little.md) | Receipts come late, together and only if we want | Accepted |
| [0033](0033-checks-stay-fast.md) | Checks stay fast, and say where the time goes | Accepted |
| [0034](0034-texts-come-from-language-files.md) | Texts come from language files | Accepted |
| [0035](0035-forms-explain-themselves.md) | Forms explain themselves | Accepted |
| [0036](0036-we-choose-who-knows-our-name.md) | We choose for each contact whether they know our name, and see who does | Accepted |
| [0037](0037-introductions-are-no-check.md) | Contacts can introduce people, but this is no check | Accepted |
| [0038](0038-public-addresses-show-weekly-keys.md) | Public addresses show keys that change every week | Accepted |
| [0039](0039-familiar-screens-with-visible-warnings.md) | Screens are familiar, and warnings stay visible | Accepted |
| [0040](0040-pictures-travel-inside-the-chat.md) | Pictures travel inside the chat | Accepted |
| [0041](0041-pictures-are-decoded-in-their-own-program.md) | Pictures are decoded in their own program | Accepted |
| [0042](0042-voice-messages-have-a-constant-size.md) | Voice messages have a constant size | Accepted |
| [0043](0043-notes-belong-to-one-message.md) | Answers, reactions and changes are notes about one message | Accepted |
| [0044](0044-order-stays-on-this-device.md) | Search, stars and the order of chats stay on this device | Accepted |
| [0045](0045-the-shorter-time-counts.md) | Messages disappear after the shorter of two times | Accepted |
| [0046](0046-opened-once-means-erased-first.md) | What opens once is erased before it is shown | Accepted |
| [0047](0047-forwarding-names-nobody.md) | Forwarding names nobody | Accepted |
| [0048](0048-a-place-is-a-text.md) | A place is a text, and no map is asked | Accepted |
| [0049](0049-locking-closes-the-chats.md) | Locking closes the chats | Accepted |
| [0050](0050-commits-follow-the-shared-convention.md) | Commits follow the shared convention | Accepted |
| [0051](0051-agent-setup-lives-in-the-repository.md) | Agent setup lives in the repository | Accepted |
| [0052](0052-every-file-has-a-size-limit.md) | Every file has a size limit | Accepted |
| [0053](0053-the-toolchain-is-pinned.md) | The toolchain is pinned | Accepted |
| [0054](0054-pictures-are-read-when-needed.md) | Pictures are read when they are needed | Accepted |
| [0055](0055-the-picture-decoder-is-locked-in-on-linux.md) | The picture decoder is locked in on Linux | Accepted |
| [0056](0056-small-groups-send-one-copy-to-each-member.md) | Small groups send one copy to each member | Accepted |
| [0057](0057-looks-slow-down-while-a-mailbox-is-empty.md) | Looks slow down while a mailbox is empty | Accepted |
| [0058](0058-the-picture-decoder-is-locked-in-on-macos.md) | The picture decoder is locked in on macOS | Accepted |
| [0059](0059-a-new-passphrase-gives-every-chat-a-new-key.md) | A new passphrase gives every chat a new key | Accepted |
| [0060](0060-a-hung-test-program-is-stopped-and-named.md) | A hung test program is stopped and named | Accepted |
| [0061](0061-the-picture-decoder-is-locked-in-on-windows.md) | The picture decoder is locked in on Windows | Accepted |
| [0062](0062-we-choose-who-sees-our-picture.md) | We choose who sees our picture | Accepted |
| [0063](0063-secrets-cannot-be-copied-or-printed.md) | Secrets cannot be copied or printed | Accepted |
| [0064](0064-decoders-of-untrusted-bytes-are-fuzzed.md) | Decoders of untrusted bytes are fuzzed | Accepted |
| [0065](0065-the-window-stays-out-of-screenshots.md) | The window stays out of screenshots | Accepted |
| [0067](0067-a-new-account-can-use-the-relay-of-its-invite.md) | A new account can use the relay of its invite | Accepted |
| [0068](0068-the-recovery-phrase-is-12-words-from-the-eff-list.md) | The recovery phrase is 12 words from the EFF list | Proposed |
| [0069](0069-calls-go-through-tor-with-a-constant-size.md) | Calls go through Tor, with frames of one size at one pace | Accepted |
| [0070](0070-the-keychain-can-open-the-chats.md) | The keychain can open the chats | Accepted |
| [0071](0071-the-driver-sleeps-until-the-client-next-has-work.md) | The driver sleeps until the client next has work | Accepted |
| [0072](0072-notice-a-copied-device-by-numbered-events.md) | Notice a copied device by numbered events | Accepted |
| [0074](0074-the-push-hook-runs-the-fast-checks-ci-runs-all-of-them.md) | The push hook runs the fast checks, CI runs all of them | Accepted |
| [0075](0075-an-account-keeps-its-whole-chain.md) | An account keeps its whole chain | Proposed |

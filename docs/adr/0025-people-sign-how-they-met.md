# 0025. Contacts are accounts, and both sides sign how they met

- **Status:** Accepted
- **Date:** 2026-12-26
- **Enforced by:** `attacks_on_meeting_someone_are_tested`

## Context

A contact was the Curve25519 key of one device. Accounts ([ADR-0022](0022-one-account-separate-devices.md)) need
to be tied to a chat. Showing an account inside the chat is not enough: whoever can forge Curve25519 keys, for
example with a quantum computer, could change an invite, stand in between, and pass on both true accounts. Both
people would then compare the same safety number.

## Decision

- An invite names the account that made it, as a hash of 32 bytes.
- The first message in each direction shows the author's account. It is signed with the key of the device
  ([ADR-0024](0024-two-signatures-for-accounts.md)) and names both accounts and the public keys from the invite.
- Whoever signed other keys, is another account than the invite named, or uses a device that the account does
  not list, is refused.
- The safety number stands for the two accounts. The app shows it only after the other side was checked.
- An account is one contact. A second device never becomes a second one.
- A contact whose account contradicts itself is blocked: nothing is sent, and nothing new is shown.

## Where we protect against quantum computers

| What | Protected |
|---|---|
| Reading recorded messages | Yes. ML-KEM is part of the start of a chat, and of its keys later on |
| Taking over an account or its device list | Yes, ML-DSA-65 |
| Standing in between when two people meet | Yes, by this decision |
| Saved chats | Yes. AES-256 and Argon2id do not depend on Curve25519 |
| Getting into an existing chat | Partly, see [#109](https://github.com/datadir-lab/alkanet/issues/109) |
| Hiding from relays who writes | No, see [#110](https://github.com/datadir-lab/alkanet/issues/110) |

## Consequences

- The first message in each direction has 32 KB, because two accounts and their signatures have to fit. A new
  size class was added for this.
- Older invites do not work any more. Existing chats continue: both sides get accounts, show them inside the
  chat, and compare safety numbers once more. In those chats there are no keys left to sign, so they are as
  safe as before and not more.
- People can write before the other side has answered. The app says that nobody has been checked yet.
- What is signed is our own design on top of Signal's protocol, and belongs to the review in
  [#52](https://github.com/datadir-lab/alkanet/issues/52).

## Alternatives

- **Signing only the identity key.** Rejected, because whoever forged that key could pass the signature on.
- **The whole account in the invite.** Rejected, because it has 16 KB and an invite should fit into a QR code.
- **Waiting for post-quantum authentication in Signal's protocol.** Rejected, because the version that we use has none, and
  accounts and safety numbers would change again.

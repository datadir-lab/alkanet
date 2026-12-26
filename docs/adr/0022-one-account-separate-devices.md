# 0022. One account, with separate keys on each device

- **Status:** Proposed
- **Date:** 2026-12-26
- **Enforced by:** tests that are written with the code, before this is accepted

## Context

People use a phone and a computer, and expect to be one person on both. Today a contact is the key of one
device. Copying the saved chats to a second device would use message keys twice. Every feature that is built on
this makes a change harder. The research is in [docs/research/11](../research/11-multiple-devices.md).

## Decision

- An account is a recovery key. It names the main device or its own replacement, and signs nothing else.
- The main device signs a numbered list of all devices. Contacts receive it inside encrypted chats.
- Every device has its own keys, sessions and mailboxes. Devices never share or copy them.
- A message is encrypted separately for each device of the reader, and each other device of its author.
- Only the main device adds and removes devices. The recovery key can replace the main device.
- People compare one safety number for each account, not for each device.
- The recovery key can be written down as a phrase, and replaced when that leaked. Writing it down can be
  skipped, after a clear warning.

The details are in the [spec](../specs/2026-12-26-several-devices.md).

## Consequences

- A removed device keeps what it already received. It gets nothing from contacts who have the new list.
- Someone who has the phrase first can take the account over. Contacts are warned, but cannot know who is right.
- A stolen main device can only be removed with the recovery phrase. Without one, the account has to be given
  up.
- Contacts can see how many devices an account has, and which one wrote a message.
- Sending costs more for each device, which matters most over radio.
- The phrase alone brings back the account, but neither chats nor contacts.

## Alternatives

- **One key on all devices.** Rejected, because a stolen device could then not be removed.
- **Every device may add and remove others.** Rejected, because a stolen device could remove the owner's, and
  could date this back after it was removed itself.
- **The phone passes everything on.** Rejected, because nothing works while it is off.
- **Hiding devices from contacts.** Postponed. It needs a protocol that few people have studied.

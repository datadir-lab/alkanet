# 0012. Messages have three layers

- **Status:** Accepted
- **Date:** 2026-12-26
- **Enforced by:** `carriers_cannot_reach_readable_messages`

## Context

Relays, routes and radio devices belong to people we do not know. They need enough to deliver a message,
and nothing more.

## Decision

| Layer | Holds | Who can read it |
|---|---|---|
| Event | What was said or done, with a fallback text | Members of the chat |
| Sealed message | The encrypted event | Members of the chat |
| Envelope | Single-use routing tag, expiry, size class and the sealed message | Anyone who carries it |

- An envelope names no sender, recipient or chat.
- One event has one ID, inside the encryption. If it arrives by several routes, it is shown once.
- Unknown versions are rejected. There is no downgrade.
- `envelope`, `crypto`, `routes`, `relays` and `apps/relay` only carry messages. They may depend on each
  other and on `design`, but not on slices that hold keys, contacts or chats.

## Consequences

- A relay is built without any code that knows about people or chats, so a mistake there cannot reveal them.
- Relays cannot sort, search or moderate content. That happens on people's devices.
- Relays still see mailbox activity, timing and size class. The design does not hide those.
- The test checks dependencies between crates. That envelopes leak nothing else must be shown by tests of
  the message format ([#5](https://github.com/datadir-lab/alkanet/issues/5)) and by outside review.

## Alternatives

- **Two layers, with sender and recipient visible to relays.** Rejected, because it shows who talks to whom.
- **A separate format for each route.** Rejected, because a message could then not change route on its way.

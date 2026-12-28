# 0044. Search, stars and the order of chats stay on this device

- **Status:** Accepted
- **Date:** 2026-12-28
- **Enforced by:** `attacks_with_order_are_tested`

## Context

With many chats, people search, star, pin, mute and archive. What someone looks for, and which chats they hide or keep
in sight, says a lot about them. An index for searching would hold every word of every chat once more.

## Decision

- Search reads the chats that are open in memory. There is no index, and what was typed is not saved.
- Pinned, muted, archived and marked for later are labels of a chat. They are part of its sealed record.
- A star is part of the sealed notes about a message. It is erased with the message.
- None of this creates an event, so neither contacts nor relays learn about it.
- Requests of new people stay above pinned chats, and cannot be archived or muted.
- A new message does not bring an archived chat back.

## Consequences

- Searching needs no more care than the chats themselves, but it takes longer with more messages.
- Words inside pictures and recordings are not found.
- More devices of one person would have to agree about labels, which is not decided yet.

## Alternatives

- **A sealed index on the disk.** Rejected for now. It is one more copy of everything, and deleting a message would
  have to reach it too.
- **Archived chats come back with a new message.** Rejected, because then others decide what is on the screen.

# 0045. Messages disappear after the shorter of two times

- **Status:** Accepted
- **Date:** 2026-12-28
- **Enforced by:** `attacks_with_time_are_tested`

## Context

People whose device can be taken or borrowed want chats to become empty by themselves. In other messengers, one person can
change the time for both, so they can also switch it off just before the other one writes something.

## Decision

- Each person can wish that new messages stay for a day, a week or 90 days. If both do, the shorter time counts.
- There are only these times, because an unusual one could identify a person.
- The author's app puts the time inside every message. Later wishes do not change older messages.
- For the author, the time starts with writing. For the other person, it starts when the message arrives, because it
  can be on its way for longer than it may stay.
- When the time is over, the text, pieces, notes, the time of writing and copies in memory are erased. What was not
  sent yet is not sent any more. An empty place without any of this stays, so that the message cannot arrive again.
- Both people see in the chat how long messages stay, and the app says what this cannot prevent.
- Relays are not told. Their own limit is the same for all messages.

## Consequences

- A message can disappear before it was read.
- A device that is switched off erases when it is switched on again.
- A wrong clock erases too early or too late.
- Versions of the app from before this decision do not show such messages.
- The ID of the message stays on the disk, inside the sealed chat.

## Alternatives

- **One time for both, set by whoever was last.** Rejected, because anyone could switch it off for the other person.
- **The time starts with reading.** Rejected for now. It would need more records about when someone read what.
- **Free choice of the time.** Rejected, because rare values stand out.

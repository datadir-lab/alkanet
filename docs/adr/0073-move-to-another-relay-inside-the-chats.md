# 0073. Move to another relay inside the chats

- **Status:** Proposed
- **Date:** 2027-01-02
- **Enforced by:** `a_move_uses_only_what_older_versions_understand`, `a_move_is_covered_by_tests`

## Context

A device chose its relay once, when it was created. Whoever began with a relay without an onion address could
never receive through Tor, and nobody could leave a relay that stopped working (#116). Relays hold no identity,
so a move needs no new account, only new mailboxes that every device which writes to us learns about.

## Decision

- `Client::move_relay` makes the new relay ours. Every device with a mailbox of ours gets a new one there: the
  device of each chat, the other devices of each contact, and our own devices. Open invites and public addresses
  stay at their relay until they are used, expire or are replaced.
- A new mailbox is announced only after the new relay answered `Done` to its first `Open`, so that nobody writes to
  a mailbox that does not exist (ADR-0013). It is opened when the old mailbox would be looked into next, with the
  pauses of ADR-0057, so that the relays do not see all mailboxes of one person change at once.
- The announcement uses what older versions already understand: a `Hello` with the new relay and mailbox to the
  device of a chat, with the name that this contact was told or none (ADR-0036), and an `Invite` without keys to
  every other device. There is no new kind of event and no change to the relay protocol.
- A device applies news about where another device receives only if it was sent later than the last news from
  that device. A relay that holds back an older move cannot send anyone back to a mailbox that is gone.
- An old mailbox stays until an envelope arrived in a newer mailbox of its device, and the old one answered
  `Empty` after that. Then it is dropped. Each old mailbox is looked into only on a route that its chat allows: an
  old relay without an onion address is not used in private mode, and the person sees who has not moved yet.
- Each mailbox keeps its own relay. A record holds the relays of the mailboxes that are not at ours, which new
  mailbox replaces which, and when each device last told us where it receives. Records from before this decision
  read as all mailboxes being at our relay (ADR-0021).
- The app offers private mode after a move to a relay with an onion address, and never changes the mode by itself.

## Consequences

- Contacts on older versions follow a move without an update.
- During a move, a device looks into one more mailbox for each device that writes to it.
- A contact who never comes back keeps an old mailbox in use. Its looks slow down, and the person sees who it is.
- A call from a contact who has not moved yet fails, and works again after the move.
- The old relay sees the mailboxes of one person go quiet within a while, and the new relay sees them appear. The
  spreading makes this harder, but does not prevent it (T75, T184).

# 0032. Receipts come late, together and only if we want

- **Status:** Accepted
- **Date:** 2026-12-27
- **Enforced by:** `attacks_with_receipts_are_tested`

## Context

Our app confirmed every message at once. A contact could learn from the times when our device is on, and studies show
that this gives away daily routines ([docs/research/13](../research/13-first-contact.md)). Someone with an unused
invite could fill its mailbox, and see from the free space when we fetched something.

## Decision

- A receipt waits between one and five minutes, by chance. Everything that arrived until then is confirmed together.
- When we write to someone, receipts for them go along. They see that we are there anyway.
- Receipts for one and for up to ten messages have the same size.
- Receipts can be switched off for each contact. The contact is not told, and nothing is confirmed later.
- Before we accept someone, there are no receipts at all
  ([ADR-0030](0030-people-agree-before-they-are-contacts.md)).
- The first message to an invite that is no request ends the invite. Our app never looks into that mailbox again, and
  says why the invite does not work.
- A relay counts how many envelopes a mailbox got in a day, not how many are still there. A full mailbox looks the
  same whether its owner was there or not.

## Consequences

- "Delivered" appears some minutes later than in other messengers.
- A contact with receipts still learns that our device was on in the last minutes. Only switching them off stops that.
- Whoever has an invite can spoil it. They could also have used it, so the author needs a new one either way.
- A mailbox takes 1,000 envelopes a day. After that, messages wait at their author until the next day. A relay may
  have to keep more than before for someone who is away.
- Relays and whoever watches the network still see when we connect.

## Alternatives

- **No receipts.** Rejected, because people then cannot tell a lost message from an unread one.
- **Telling contacts that receipts are off.** Rejected, because it would invite pressure to turn them on.
- **An answer that hides a full mailbox.** Rejected, because messages would be lost without anyone knowing.

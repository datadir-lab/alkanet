# 0066. Updates go to each contact alone

- **Status:** Accepted
- **Date:** 2026-12-31
- **Enforced by:** `updates_are_tested_from_the_attackers_side`

## Context

People want to share a small moment with everyone they know, without writing to each of them. Other messengers send one
copy to a list, which needs a group key and a server that knows the list. Alkanet has neither, and a list inside the
message would tell every recipient who else got it.

## Decision

1. Each chosen contact gets a copy of their own, in the existing one-to-one chat (ADR-0016). There is no group key and no
   list of recipients in any message.
2. A recipient learns only that the event is an update, so others may get it too. They learn no names and no count.
3. Event kind 23, "update": a kind (1 byte, only 1 text or 9 piece of a picture), then the content of that kind. Older
   versions see an unknown kind with an empty fallback text, and show nothing (as for kind 16, ADR-0045).
4. An update always stays one day. It is never inside kind 16, nor is anything else inside it, and a chat's timer does
   not change it.
5. On a recipient's device, it ends at the earlier of arrival + 24 h and the author's time of writing + 24 h. One that
   arrives later than that is never shown. An empty place stays, so that it cannot arrive again (as ADR-0045).
6. On the author's device, each copy ends at writing + 24 h. What was not sent by then is not sent any more.
7. Who gets updates is a list on this device. It is empty at first, and with nobody in it, an update is refused.
8. Only accepted contacts can be in the list (ADR-0030). Removing someone does not take back what they have.
9. At most 100 people are in the list. A picture is up to 16 envelopes, so that is up to 1,600 envelopes from one device.
10. Each copy leaves after its own random wait of 1 to 5 minutes (as receipts, ADR-0032), so that a relay sees no burst
    into many mailboxes. A waiting copy does not hold back the messages of its chat.
11. Updates are not shown in chats, but on their own page, newest first.
12. Updates cannot be forwarded, answered, reacted to, changed or opened once. Each is refused, also when it arrives.
13. The author can take an update back early: kind 14, "taken back", goes to everyone who got a copy.
14. "Delivered" works as for messages (ADR-0032). The author sees how many of the chosen contacts got it, never who
    looked. Looking at an update sends nothing.
15. A recipient can hide the updates of one contact. They are not told, and nothing is sent back to them.
16. Relays are not told. Envelopes expire as for every message.
17. A copy goes to every listed device of that contact, with the same IDs and after the same wait, so each of their
    devices shows it once.

Tests: `src/messaging/core/tests/meeting/updates/` and `src/envelope/core/tests/update.rs`.

## Consequences

- Every copy is sealed separately, so a picture to 100 people is up to 1,600 envelopes, and the device keeps one copy of
  the picture for each chat until the day is over.
- A relay that watches for longer can still link mailboxes that often get envelopes in the same minutes.
- Two recipients who compare can see that they got the same picture or text (as ADR-0047).
- A wrong clock of the author in the past hides updates early. In the future, the arrival limit still holds.
- "Seen" notices, only when both people agree, are left for later.
- Our own other devices do not show our updates yet: the copy for own devices (kind 21) carries only kinds 1 and 9 to 18.

## Alternatives

- **One copy for a list, with a group key.** Rejected: it needs a server that knows the list, and tells members who else
  is in it.
- **Updates in the chat.** Rejected: they would mix with messages, and could be answered or forwarded.
- **Sending all copies at once.** Rejected: a relay would see one burst into many mailboxes.

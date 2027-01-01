# 0057. Looks slow down while a mailbox is empty

- **Status:** Accepted
- **Date:** 2026-12-31
- **Enforced by:** `pauses_double_while_a_mailbox_is_empty`, `only_the_mailbox_with_an_envelope_speeds_up`, `nothing_that_ana_does_speeds_up_her_looks`, `private_pauses_vary_by_chance_at_every_step`, `a_message_after_a_quiet_time_arrives_within_the_longest_pause`, `replies_in_a_conversation_arrive_as_fast_as_before`

## Context

The app asked the relay for the next envelope of each mailbox every 2 seconds in fast mode, and every 8 to 16 seconds
in private mode, also when nothing arrived for days. One simulated quiet day cost 42,772 looks and 31.4 MB for each
contact in fast mode, and 7,038 looks and about 26 MB in private mode (#169). Phones would pay for this with data and
battery.

A relay sees when each of its mailboxes is looked into. Anything that changes the pauses of several mailboxes at the
same moment lines them up, and shows that they belong to one person (T75). A change of pauses right after we drop off
a message would show a relay that holds both mailboxes who writes to whom (T63).

## Decision

- After each empty answer, the pause of that mailbox doubles: in fast mode from 2 s up to 60 s, in private mode from
  8 s up to 120 s, plus a part by chance of up to as much again at every step, also at the longest pause.
- An envelope in a mailbox makes only that mailbox quick again. For 5 minutes after it, its pauses stay at the
  shortest, because a reply may come, and then they double again.
- Nothing that the person does changes a pause: not writing, not opening the app, not reading. Errors keep their own
  pause.
- The pauses are not saved. After a start, every mailbox begins quick, as before.
- Relays are not changed. There is no new request.

## Consequences

- A quiet day costs about 1,440 looks and 1.06 MB for each contact in fast mode, and about 480 looks and 1.77 MB in
  private mode.
- The first message after a quiet time takes up to 60 s in fast mode and up to 240 s in private mode to arrive,
  instead of 2 s and 16 s. The first reply to a message that someone just wrote can wait as long, because writing
  does not make our own mailbox quick.
- Replies that keep coming within a few minutes arrive as quickly as before.
- A relay learns that the owner of a mailbox was active shortly after an envelope was taken from it. It already saw
  the envelope being taken.
- Phones with many contacts still wake their radio often, because the pauses of different mailboxes are independent.

## Alternatives

- **Looks quicken while the window is open.** Rejected, because all mailboxes would speed up together each time,
  and so be linked (T75).
- **The mailbox becomes quick when we write.** Rejected for now, because a relay that holds both mailboxes would see
  who writes to whom (T63).
- **The relay waits with its answer (long poll).** Not now: it changes the protocol, and relays would hold an open
  connection for each mailbox. It stays possible later.
- **One request for many mailboxes.** Rejected by ADR-0026, because it links them.
- **Longer longest pauses (5 to 10 minutes).** Not chosen: less data, but the first message after a quiet time would
  wait up to 10 minutes.

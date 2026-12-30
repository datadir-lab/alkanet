# 0056. Small groups send one copy to each member

- **Status:** Accepted
- **Date:** 2026-12-30
- **Enforced by:** `no_group_protocol_is_used_before_it_is_measured`, `groups_carry_their_rules_as_tests`

## Context

People want chats with several people. Other messengers run groups in three ways
([#17](https://github.com/datadir-lab/alkanet/issues/17)):

- **One copy for each member** (Threema, SimpleX groups). No server knows the group. It costs more data as
  the group grows.
- **Sender keys** (Signal, WhatsApp). They scale to about 1,000 people, but a central server keeps the member
  list. We have no such server.
- **Relays that forward** (SimpleX channels). They scale further, but can read the messages.

In all of them a member can send different messages to different people, and nobody notices. One copy for
each member makes that easy, so we have to detect it. The owner approved this design on #17.

## Decision

- A group has at most 20 members. Each text is sent as a separate copy to each member, through the one-to-one
  chats of ADR-0016. No new cryptography is written.
- Photos, voice messages and files are encrypted and uploaded once. Each member gets a separate ID and key
  for it, and some unused IDs hide how many members there are. They are fetched over Tor, from a different
  relay than the messages.
- Each message names the last messages its author saw. When a member sent different messages to different
  people, the others can see it, first as a calm note.
- The members and their roles are a list that its owners sign. Every client checks every change. After a
  split, removal wins.
- Nobody is put into a group: people are invited and agree first, as for contacts (ADR-0030).
- Roles are owner, admin, moderator and member. The app suggests at least two admins. Removing an owner needs
  two other owners ([#36](https://github.com/datadir-lab/alkanet/issues/36)).
- Groups larger than 20 come only after data, battery and lost messages are measured over Tor, in a newer ADR.
- Until then, no crate for MLS or p2panda is added, and the sender keys of Signal's library are not used.
- The rules live in `src/groups`. When that slice exists, it carries a test for each rule above.

## Consequences

- A text to 20 people costs 20 copies. A file is uploaded once, but every member fetches it.
- A relay still sees how often and when a file is fetched.
- The note about different messages is what members' apps compare. A member who sees no later message
  cannot tell.
- With fewer than three owners, owners cannot remove each other. Members can move to a new group.
- The prototypes of sender keys, MLS and p2panda ([#11](https://github.com/datadir-lab/alkanet/issues/11) to
  [#16](https://github.com/datadir-lab/alkanet/issues/16)) are deferred, and revisited before groups grow
  past 20 people. Sender keys are no longer the provisional choice.
- Encrypted groups ([#35](https://github.com/datadir-lab/alkanet/issues/35)) are built on this decision.
  The spec's first target of about 100 members waits for the measurements.
- The attacks are listed in `docs/threats/README.md`, T160 to T164.

## Alternatives

- **Sender keys now.** Rejected for now, because the member list would need a central server, and members
  could still send different messages to different people.
- **MLS now.** Rejected for now. It needs one order of changes, which is hard without a server and over Tor.
- **Prototypes first.** Rejected by the owner: slower, and not needed for 20 people.
- **Upload a picture once for all.** Rejected, because one shared ID tells the relay who belongs together.

# Groups

## Purpose

The rules of small groups of at most 20 people, without a server that knows the group
([ADR-0056](../../docs/adr/0056-small-groups-send-one-copy-to-each-member.md)). This part holds only the rules, as
pure code: no screens, no network and no new message kinds yet.

## Public interface

- `MemberList`: the members and roles of one group, from signed `Change`s. `start` takes the change that created the
  group, `receive` checks every other change, `members`, `invites`, `heads`, `changes` and `encode` read it.
  `confirmed_by` and `unconfirmed(change)` tell which members have shown that they have a change.
- `Change`, `Draft`, `Kind`: `Create`, `Invite`, `Agree`, `Remove`, `Leave`. `Change::sign` signs through the
  `Signer` of `alkanet-crypto-core`, and every client checks it with its `Verifier`.
- `send_plan`: one `MessageCopy` for each member except the author.
- `file_plan`: `FILE_SLOTS` (20) IDs in random order, one with its own `FileKey` for each member, the rest unused.
- `History::record`: gives a `Diverged` note when an author sent different messages at the same place of their
  history.
- `encode_list`, `decode_list`: the bytes of a member list, see "Group members" in
  [the message format](../../docs/protocol/message-format.md).

## Rules

- A group has at most 20 members. A 21st addition is refused.
- Each message is a separate copy for each member, sent through the one-to-one chat with them.
- A file gets a separate ID and key for each member, among unused IDs, always 20 in all.
- Each message names the last message its author saw from each member, themselves included. Two different messages
  at one place are a `Diverged` note. A lost message is no note.
- Every change is signed by its author, an owner, or by the member who leaves or agrees. A change with a bad
  signature, from a non-owner or a non-member, or after a refused change, is refused by every client.
- Nobody is a member before their own signed agreement to an invite.
- Removing an owner needs the signatures of two other owners.
- After a split, removal wins: every valid removal counts, and the other changes of a member that a concurrent
  removal takes out do not. Two owners who remove each other both leave. The result does not depend on the order
  in which changes arrive.
- Changes are named by their author and a random ID, and follow the changes they name. A replayed change changes
  nothing. Of two versions of one change, the smaller bytes count.
- No I/O, clock or randomness here, and no cryptographic crate
  ([ADR-0011](../../docs/adr/0011-core-does-no-io.md), ADR-0016).

## Tests

`cargo test --package alkanet-groups-core`. The decoder of the member list: `cargo test --package fuzz-checks` and
`cargo xtask fuzz members`. The architecture test `groups_carry_their_rules_as_tests` requires a test for each rule.

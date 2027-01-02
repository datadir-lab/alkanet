# Group membership rules

Who can add, remove, promote and demote people in a group, and what happens when changes cross during a
network split. These rules belong to the design of [ADR-0056](../adr/0056-small-groups-send-one-copy-to-each-member.md)
(at most 20 members, one copy of each text for each member). The exam in `tests/groups` checks them on a
model without encryption; the group code in `src/groups` must pass the same exam when it is built
([#35](https://github.com/datadir-lab/alkanet/issues/35), [#36](https://github.com/datadir-lab/alkanet/issues/36)).

## Roles

Roles, highest first: owner, admin, moderator, member.

| Action | Who can do it |
|---|---|
| Add a member | owner, admin |
| Remove a member | owner, admin, moderator |
| Promote to moderator, or remove or demote a moderator | owner, admin |
| Promote to admin, or remove or demote an admin | owner |
| Promote to owner | two owners sign when the group has two or more owners. A lone owner can promote alone |
| Remove or demote an owner | two other owners sign. With fewer than three owners this is not possible |
| Leave | anyone, themself |

- Nobody promotes or demotes themself. Leaving is the way out.
- Removing an owner needs two other owners, as the architecture design decided (section 5). Promoting to
  owner needs two owners as well, so that one stolen owner device cannot make two puppet owners who then
  remove the real ones. An owner of the project chose this on 2026-12-31.

## Who signs

ADR-0056 says that the members and their roles are a list that its owners sign. Here this means:

1. The group starts with a change that its first owner signs. Every later change names the changes its
   authors had seen, so the list is a graph of signed changes that grows from that first one.
2. A change is signed by the people the table above requires: one owner, admin or moderator for most
   changes, two owners for changes to owners. Every client checks every signature and every right against
   the state the change had seen.
3. No change is signed by anyone else on behalf of the group, and no server keeps the list.

## When changes cross

These rules follow "strong removal" of p2panda.

1. Every change is signed and names the changes its authors had seen. The changes form a graph, not a
   list. Clocks and timestamps count for nothing.
2. A demotion counts as a removal of the higher role.
3. After a split, removal wins. Every change by a removed person that the removal had not seen is void.
   This includes adds, promotions, removals and texts written during the split. It carries over: a change
   or text by someone whose role came only from void changes is void too, for example one by a person whom
   the removed person let in during the split.
4. Two people who remove each other at the same time are both removed. Their other unseen changes are void.
5. A removal and a promotion of the same person at the same time: the person is removed.
6. A removal and a re-add at the same time: the person stays removed. Only an add that has seen the removal
   brings them back.
7. A person who comes back after a removal is a new member: new keys, no older messages.
8. A change that refers only to old state, made after its author was removed ("backdated"), is void by rule 3.
9. A group can end with no owner, by rule 4. It still works for texts. Nobody can become owner. People can
   move to a new copy of the group.
10. A change from someone who was never allowed to make it is refused, and changes nothing on any device.

Details that the rules above leave open, as the model in `tests/groups` decides them:

- A text names the changes and the texts its author had seen. A removal "has seen" a text when the text is
  among those its authors or the changes before it had seen.
- A removal is void when a removal of one of its signers that counts had not seen it, unless that removal
  removes one of its own signers in return (rule 4). A void removal voids nothing.
- A change counts only if its signers hold the role it needs in the state made of the earlier changes
  that count.
- Both checks are made again, starting from every removal, until the removals that count stay the same.
  If they ever come back to an earlier state, only the removals in every state of that cycle count. So
  three or more people who remove each other in a circle all keep their place. This is rare, and every
  device decides it the same way.
- Texts are not part of the graph of changes, so a member who does not get a text can still check every
  later change.

## What is not decided here

- Invitations and agreeing to join (ADR-0030, ADR-0056) come with #35.
- What a relay learns about who is in a group. The exam checks only who can read what.
- The keys. The model has none; passing the exam is not a security review.

## Sources

1. p2panda, strong removal: <https://p2panda.org/2025/07/28/access-control.html>, <https://docs.rs/p2panda-auth>
2. Weidner, Kleppmann and others, DCGKA, CCS 2021: <https://eprint.iacr.org/2020/1281>
3. Keyhive and BeeKEM: <https://www.inkandswitch.com/keyhive/notebook/>
4. Matrix, Project Hydra and state resolution v2.1: <https://matrix.org/blog/2025/08/project-hydra-improving-state-res/>
5. Jacob and Stuber, formal verification of local-first access control, 2026: <https://arxiv.org/abs/2604.23560>
6. Our research: `docs/research/04-prior-art.md`, section "Revoking an admin during a partition".
7. The architecture design, section 5: [2026-12-25-architecture-design.md](2026-12-25-architecture-design.md#5-groups-and-spaces)

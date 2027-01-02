# Group tests

## Purpose

The exam for group membership: who can add, remove, promote and demote, and what happens when changes
cross during a network split. The rules are in `docs/specs/2026-12-31-group-membership-rules.md`. The
group code of `src/groups` must pass this exam when it is built (#35, #36).

## Public interface

- `candidate::Candidate`: what a group implementation offers the exam: create, draft and cosign a change,
  publish it, write a text, receive any wire bytes, read texts, list members and roles, and list who has
  not yet seen every removal.
- `world::World`: people with one device each on the simulated network of `test-support` (ADR-0017),
  with splits, loss, repeats and an attacker who gets every wire byte.
- `scenarios`: the scenarios S1 to S15, each for any candidate. `exam::exam` runs one for every seed, on
  a perfect and on a poor network, and names the seed that fails.
- `model::Reference`: the rules without encryption. `model::Wrong`: a model where the last change wins
  and one owner makes another, which shows that the exam can fail.

## Rules

- Every scenario checks every device that follows the rules: the same members and roles at the end, and
  who can read which text. Removed and outside people get every wire byte and must read nothing more.
- Signatures and the copies of texts are stand-ins without cryptography (ADR-0016). A real candidate
  brings its own keys, which live in `src/crypto`. Passing the exam is not a security review.
- Unverified here: what relays learn about who is in a group, and how fast texts arrive.
- Only owners can remove each other: the table lets nobody else remove someone of their own role.
- Seeds in the gate are few (`exam::SEEDS`). Longer runs belong to the nightly job.

## Tests

`cargo test --package group-tests`

Repeat one failing run with the seed it printed, for example
`ALKANET_SEED=3 cargo test --package group-tests removal_wins_after_a_split`.

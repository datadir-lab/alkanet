# 0023. Every known attack is listed, and tested or admitted

- **Status:** Accepted
- **Date:** 2026-12-26
- **Enforced by:** `every_threat_is_tested_planned_or_admitted`, `threats_have_their_own_ids`

## Context

Accounts are taken over through features such as linking and recovery, not through broken encryption. See
[docs/research/12](../research/12-account-takeover.md). Tests that show a feature working do not show this. A
threat model that nobody checks soon describes another program.

## Decision

- [docs/threats](../threats/README.md) lists the attacks we know. Each one names tests, open issues, or the
  reason why it is not solved.
- A feature that lets someone in, or changes who may get in, lists its attacks before its code is written.
- Such tests are written from the attacker's side: they hold everything the attacker would have, and check that
  it is not enough.
- "Not solved" is a valid state. The app must not promise anything about it.

## Consequences

- Reviewers and users can see what is missing, and so can attackers. The list contains nothing that is not
  already public or obvious from the code.
- The check proves that a test exists, not that it is good. Deliberately broken code shows more, and is part of
  [#8](https://github.com/datadir-lab/alkanet/issues/8).
- Whether a planned issue is still open is checked in review.

## Alternatives

- **A threat model as a document only.** Rejected, because nothing would keep it true.
- **Keeping the open points secret.** Rejected, because people have to decide with them in mind.

# 0037. Contacts can introduce people, but this is no check

- **Status:** Accepted
- **Date:** 2026-12-27
- **Enforced by:** `attacks_with_introductions_are_tested`

## Context

People meet through friends. Whoever introduces two people can stand between them, or send a third person
([docs/research/13](../research/13-first-contact.md)). Nobody should find out who knows whom without agreeing.

## Decision

- A contact asks two of their contacts, with names that they choose for this. Our own names for people are not used.
- The second person is asked only after the first one agreed. Someone who does not want to is not mentioned, and
  nobody is told.
- The first person gives an invite for one use ([ADR-0030](0030-people-agree-before-they-are-contacts.md)), and is
  asked again when someone uses it. The app of whoever introduces passes it on only if it belongs to who agreed.
- The app says who introduced someone until both have compared codes. An introduction never counts as a check
  ([ADR-0031](0031-people-compare-codes-step-by-step.md)).
- At most four suggestions of one contact wait. More are ignored.

## Consequences

- A dishonest friend can still stand between two people. Comparing codes reveals it, and the app says whom to doubt.
- Whoever introduces two people learns whether the first one agrees, but not whether the second one does.
- The second person learns the relay and the account of the first one before deciding, like with every invite.
- The app of whoever introduces has to be online between both answers.

## Alternatives

- **Sending the accounts of both along, so that nobody can be exchanged.** Rejected, because they come from the same
  person who could lie, and would look like proof.
- **Asking both at once.** Rejected, because one of them would learn about the other for nothing more often.

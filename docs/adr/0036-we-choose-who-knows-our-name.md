# 0036. We choose for each contact whether they know our name, and see who does

- **Status:** Accepted
- **Date:** 2026-12-27
- **Enforced by:** `attacks_with_names_are_tested`

## Context

Our name could be told only while using an invite, and the app did not show who had it. Other messengers send a new
name or picture to everyone at once. People asked for a way to see who has them
([docs/research/13](../research/13-first-contact.md)).

## Decision

- Nobody learns our name by itself. We tell it to one contact at a time, and each can be told another one.
- Changing our own name tells nobody.
- The app shows for each contact which name they were told. If it does not know, it says so.
- A name can be taken back. The app says nothing about what the person remembers.
- A new name from someone else changes only what they claim. Our own name for them and the check stay, and it is
  compared with our other contacts again ([ADR-0030](0030-people-agree-before-they-are-contacts.md)).
- An older name that arrives late is ignored, by the clock of its author.
- Pictures will follow the same rules.

## Consequences

- Telling a new name to many people takes a while.
- Two contacts can compare what they were told. Different names do not hide that it is the same account.
- If someone sets their clock back, we ignore their new names until it has caught up.
- An app that was changed can keep a name that we took back.

## Alternatives

- **Tell everyone who knew the old name.** Rejected, because people who change their name often have a reason not to
  tell all of them.

# 0030. People agree before they are contacts, and names prove nothing

- **Status:** Accepted
- **Date:** 2026-12-27
- **Enforced by:** `attacks_by_strangers_are_tested`

## Context

Whoever used an invite became a contact at once. They chose the name that we saw, and our app answered by itself.
Invites leak, get forwarded, and are used by the wrong person. In practice, people are deceived by names and
pictures, not by broken encryption. The research is in [docs/research/13](../research/13-first-contact.md).

## Decision

- An invite is made for a named person. It works once, ends after 14 days, and can be withdrawn. Only the clock of
  its author counts.
- Whoever uses it has to be accepted. Until then our app sends them nothing, for any kind of message, and does not
  visit the mailbox again. Their messages wait at the relay.
- Declining is silent. It looks the same as if we were away.
- The name that we gave someone is the one that is shown. It is never sent, and nobody else can change it.
- What people call themselves is shown as a claim. It is cleaned of invisible characters, hidden until we want to
  see it, and compared with the names of our contacts, also for letters that only look alike.
- Our own name is told only to people for whom we chose that.
- There is no search for people, no directory, and no list of who else uses the app.
- Nothing in an invite says how many others there are.

## Consequences

- Accepting costs one more step, also for the right person. No other messenger that we looked at asks for it with
  invites that work once.
- A stolen invite is not made harmless. Its owner is asked about it, and can still accept the wrong person.
- Someone whose invite was used by somebody else only sees that they wait. Telling them would tell strangers that we
  are there.
- An invite that is used late is accepted once, if we were away since before it ended. We are still asked.
- Two people with invites from the same person can find that out, because account, relay and device key are the same.
  Spaces will use separate accounts ([#37](https://github.com/datadir-lab/alkanet/issues/37)).
- The list of similar letters covers what looks like Latin letters and digits. Other scripts are only compared
  letter by letter.
- Unused invites from before this decision do not work any more.

## Alternatives

- **Accept by itself, and mark as not checked.** Rejected, because the app would have answered a thief before
  anyone looks.
- **Show an error to the second person who uses an invite.** Rejected, because it answers strangers.
- **Send our name by itself.** Rejected, because a leaked invite would then collect names.
- **A crate for similar letters.** Rejected, because a list of 9 KB made from Unicode's own data is enough.

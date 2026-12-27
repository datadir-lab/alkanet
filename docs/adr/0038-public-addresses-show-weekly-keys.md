# 0038. Public addresses show keys that change every week

- **Status:** Accepted
- **Date:** 2026-12-27
- **Enforced by:** `attacks_on_public_addresses_are_tested`

## Context

Journalists and helplines have to be reachable for people they do not know. An invite works for one person. The public
address of a newspaper has already belonged to an impostor ([docs/research/13](../research/13-first-contact.md)).

Single-use keys protect the first message best. But a stranger can take all of them, and then nobody else can write, or
everyone gets weaker keys without noticing.

## Decision

- A public address is off at first. It needs an account of its own, without private chats.
- The address names the relay, a mailbox and the account. It stays the same until its owner replaces it.
- The relay shows a card with public keys, which the account signs together with the mailbox. Any number of people can
  use them.
- The app replaces the keys every week. It deletes the old ones two days later, if nothing waits in the mailbox any
  more, and after two weeks in any case.
- The keys come from the Signal library, like all others ([ADR-0016](0016-signal-library-for-chats.md)), without the
  one-time key, which it allows. The first message is still protected against quantum computers.
- The app keeps both accounts behind one passphrase, and runs them side by side. Each has its own name, code and
  contacts. Nobody can be introduced from one to the other, and the app never fills in the private name for people from
  the public address. It does compare names in both, to warn about copies.
- Whoever asks can write only after being accepted. Then they get a mailbox that is only for them.
- At most 20 requests wait on the device. The others wait at the relay.

## Consequences

- Whoever records requests and copies the device can open those of the last nine days, and of up to three weeks during a
  flood. A request holds a name, a relay and an account, but no text. Chats are not affected.
- A relay can hide a card, or show one that is up to two weeks old. Nobody is found then, but nobody else either.
- After two weeks without the app, nobody finds the address until the app runs again.
- A public address names its relay. If the private account uses the same one, its contacts can recognise it, and the relay
  can compare IP addresses if Tor is not used. The app says so, and another relay can be entered.
- Whoever unlocks the app sees both accounts.
- Replacing the address stops a flood. Contacts keep their own mailboxes.
- Someone who was declined can ask again.

## Alternatives

- **A supply of single-use keys at the relay.** Rejected, because a stranger can empty it.
- **A directory with names.** Rejected, because whoever runs it decides who gets a name, and names can be taken over.
- **The private account behind the address.** Rejected, because everyone could link both.
- **Asking strangers for work or money.** Not now. It hurts people with old phones more than attackers.

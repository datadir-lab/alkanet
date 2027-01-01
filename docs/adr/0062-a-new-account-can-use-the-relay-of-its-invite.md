# 0062. A new account can use the relay of its invite

- **Status:** Accepted
- **Date:** 2026-12-31
- **Enforced by:** `starting_from_an_invite_is_tested`

## Context

The first screen asked for a relay. Someone new has none, and there is no public relay, so the first person who set
up an account alone stopped there ([#137](https://github.com/datadir-lab/alkanet/issues/137)). People usually start
because someone invited them, and every invite and public address already names the relay of its author, with its
key. A relay creates a mailbox for any new address on first use, so it accepts a newcomer without a change.

## Decision

- The first screen asks first whether someone got an invite or address (the default), or has a relay address.
- With an invite, it asks for a name, the invite, a name for its author, and a passphrase. There is no relay field.
  The new account uses the relay of the invite, and asks its author with the same invite. It is one press.
- Before that press, a note under the invite says whose relay it is, that it sees the IP address unless it has an
  onion address, and that it cannot read messages. An onion relay means the account uses Tor, as before.
- The invite is tried before anything is saved. A damaged or expired invite is explained under its field, and no
  account is left behind.
- A public address works the same way.
- "I have a relay address" keeps the earlier form unchanged.
- The command-line client takes an invite in place of a relay: `alkanet-cli <name> <invite>`.
- No relay is built into the app.

## Consequences

- People can start with only an invite from someone they know.
- Invites pass on the relay of whoever made them. A circle of friends can end up on the relay of its first member,
  which then sees their IP addresses (outside Tor) and when they fetch. It is a single point for that circle, not for
  everyone. Changing the relay later ([#116](https://github.com/datadir-lab/alkanet/issues/116)) is the main way out.
- Relays serve more people whom their operators did not pick, within the limits they already have.
- Whoever sends an invite also chooses the relay of the newcomer. The relay learns times and addresses, never content.

## Alternatives

- **A list of relays by different people, shipped in the app.** Rejected for now: someone must vet operators and keep
  the list current, and every newcomer's IP address would go to a few listed relays, which are easy to block or watch.
  It can come later as an opt-in list.
- **The app runs its own relay.** Rejected: desktops behind routers are reachable only as onion services, and messages
  would arrive only while that computer is on, which breaks ADR-0013.
- **Keep asking for an address, with better explanations** (#135). It still leaves newcomers without a relay.

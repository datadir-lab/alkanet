# 0026. Private mode reaches relays only as onion services, through a separate Tor

- **Status:** Accepted
- **Date:** 2026-12-26
- **Enforced by:** `attacks_on_the_tor_route_are_tested`

## Context

Relays see the IP address of everyone who connects directly. Tor hides it, but brings its own risks: the last
computer in the Tor network sees whatever leaves it, a relay can compare which mailboxes are used on one
connection, and a wrong setting can quietly go around Tor.

There are two ways to use Tor: Arti as a library, or a Tor program that runs next to the app. We tried
`arti-client` 0.49.0 with our dependency policy on 2026-12-26. It raises the number of crates from 265 to 643,
and needs exceptions for two licences, several duplicate crates, and three advisories, one of them about a
vulnerability in `rsa`.

## Decision

- Private mode connects only to version 3 onion services. Our requests contain secrets of mailboxes, and this way
  the Tor network cannot read them.
- A relay can have a direct and an onion address. The mode chooses which one is used. An onion address is never
  looked up or used directly, also when it is damaged.
- `src/routes/adapters/tor` speaks SOCKS 5 with a Tor program on the same computer, and connects to nothing else.
- Every mailbox has its own lane, and Tor uses a separate path for each lane. A program that does not accept
  lanes is refused before it learns which relay we want.
- Pauses between looks into mailboxes vary by chance.
- If Tor is missing or fails, messages wait ([ADR-0013](0013-messages-wait.md)).

## Consequences

- No new outside crate is needed.
- People have to install and start Tor, until an app brings it along. On phones this is not realistic, so the
  question of Arti comes back with the first mobile app.
- A relay needs an onion service to be useful in private mode. Messages to contacts whose relay has none wait,
  and the app has to say so.
- Tor bridges for censored networks are a setting of the Tor program, not of our app.
- All mailboxes are still opened at the same moment when the app starts, and someone who watches the whole
  network can compare times. Both are listed in [docs/threats](../threats/README.md).
- We trust the program on this port with knowing which relays we use. Before
  [ADR-0027](0027-requests-to-relays-are-encrypted.md) it could also read secrets of mailboxes, which this
  decision first denied.

## Alternatives

- **Arti inside the app.** Postponed. It is easier for people and the better goal, but would more than double what we have
  to trust, and needs an owner to change the dependency policy.
- **Any relay through Tor.** Rejected, because the last computer in the Tor network could take over mailboxes.
- **TLS to relays with ordinary addresses.** Rejected for now. It needs certificates or pinned keys, and onion
  services already have both encryption and identity.

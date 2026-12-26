# 0014. Transports and bridges are different things

- **Status:** Accepted
- **Date:** 2026-12-26
- **Enforced by:** `bridges_are_not_transports`, `carriers_cannot_reach_readable_messages`

## Context

Both connect Alkanet to another network, so they are easily confused. For privacy they are opposites.

| | Transport | Bridge |
|---|---|---|
| Example | Tor, Bluetooth, LoRa | Another messenger |
| Handles | Envelopes | Readable messages |
| Encryption | Continues to the recipient | Ends at the bridge |
| In the app | A route | A labelled member of the chat |

## Decision

- Transports are adapters in `src/routes/adapters/`. They fall under the rule for carriers in
  [ADR-0012](0012-three-message-layers.md).
- A bridge joins a chat as a member with its own keys, and runs as a separate process. It is never offered
  as a route or a mode, and never used because another route failed.
- When a bridge joins, sending stops until the user decides. The chat then stays labelled.
- "Bridge" alone always has this meaning. The entry points that Tor calls bridges are written "Tor bridges",
  and are a setting of the Tor transport.

## Consequences

- Nobody can lose end-to-end encryption by choosing a route.
- Bridges need more work to set up, and cannot join unnoticed through the app.
- A member can still copy messages elsewhere by hand or with a modified app. No design prevents that.

## Alternatives

- **One plugin type for both.** Rejected, because a single permission would then cover carrying and reading.

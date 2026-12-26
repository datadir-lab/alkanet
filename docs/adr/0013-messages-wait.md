# 0013. Messages wait instead of using a weaker route

- **Status:** Accepted
- **Date:** 2026-12-26
- **Enforced by:** `waiting_is_tested_once_routes_exist`

## Context

When Tor is blocked or a relay is down, an app can send another way and reveal an IP address, or it can
wait. People at risk often learn about the first only when it is too late.

## Decision

- If no allowed route works, the message waits, and the app says why.
- A waiting message keeps the protection it was written with. Choosing a weaker mode later does not release
  it. Its author can withdraw it and send it again.
- Choosing a stricter mode applies at once, also to waiting messages.
- Only a person can choose a weaker mode. The app first says what is exposed. Plugins, spaces and network
  errors cannot.
- `core` in `routes` decides this. Adapters report failure, and never try another route themselves.

## Consequences

- Messages sometimes arrive late or expire unsent. Showing that clearly is part of the feature.
- A censor can delay messages, but cannot push people onto a weaker route.
- `src/routes/core` does not exist yet. From its first commit, the test requires it to contain
  `a_message_waits_when_no_allowed_route_works` and `a_waiting_message_keeps_its_protection`.

## Alternatives

- **Falling back automatically with a notice.** Rejected, because the notice comes after the exposure.
- **Asking for every message.** Rejected, because people learn to press "yes".

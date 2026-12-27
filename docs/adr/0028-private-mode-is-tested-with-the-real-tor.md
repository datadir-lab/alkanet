# 0028. Private mode is tested with the real Tor, on a private network

- **Status:** Accepted
- **Date:** 2026-12-27
- **Enforced by:** `private_mode_is_tested_with_the_real_tor`

## Context

Private mode depends on what the Tor program does: it keeps lanes apart, reaches onion services and refuses other
addresses. Our tests only had a pretended Tor, which does what we believe Tor does. Tests on the public network
would depend on it, disturb it and show our traffic to others.

## Decision

- `tests/tor` starts a whole Tor network on one computer: its own authorities, relays, onion services and a client.
  This adds a layer to [ADR-0017](0017-test-beds.md).
- It uses the official program of the Tor Project. `plugins/tor/tor.sha256` pins the version and hash for each system.
  `cargo xtask tor` downloads it, and unpacks nothing with another hash.
- The network starts once, all tests run on it, and it is stopped. If the test run is killed, each Tor program
  notices that and stops itself.
- Nothing leaves the computer. Every program binds its connections to `127.0.0.1`, and a test looks at all of them.
- It is part of `cargo test`, so hooks and CI run it on Linux, Windows and macOS.

## Consequences

- `cargo test` takes about two minutes longer, most of which is waiting for the network.
- The first run downloads about 20 MB. Tests need `openssl`, which makes the keys of the authorities.
- Someone has to raise the pinned version. [ADR-0029](0029-the-tor-plugin-brings-a-pinned-program.md) adds a
  check for new ones.
- A small network on one computer says nothing about speed, blocking or attacks on the public network.

## Alternatives

- **Chutney, the Tor Project's own tool for this.** Rejected, because it needs Python and an
  installed Tor, whose version would differ between computers.
- **The public network.** Rejected for automated tests. People try it by hand.
- **Only the pretended Tor.** Kept as well, because it is fast and can misbehave on purpose.

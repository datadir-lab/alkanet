# Tests with the real Tor

## Purpose

Shows that private mode works with the official Tor program, on a private network that never leaves the computer.

## Public interface

- `network`: `Network::start` makes authorities, relays, onion services and a client. `Network::stop` checks that
  nothing is left.
- `service`: `serve` runs a relay behind an onion service, and notes which mailbox each circuit is used for.
- `connections`: which addresses a program is connected with, as the system tells it.
- `suite`: runs tests at the same time on one network.

To add a test, write a function that takes a `&Network`, and list it in `tests/network/main.rs`. Take a new
`network.service()`, or `network.client()` for a Tor program of your own that can be stopped.

## Rules

- All tests share one network. None of them may stop or change it for the others.
- Only the program in `tor.sha256` runs ([ADR-0028](../../docs/adr/0028-private-mode-is-tested-with-the-real-tor.md)).
- Nothing connects to another computer.
- To raise the version, get `sha256sums-signed-build.txt` and its `.asc` from
  `https://dist.torproject.org/torbrowser/<version>/`. Check the signature with the key of the Tor Browser
  Developers, `EF6E 286D DA85 EA2A 4BA7 DE68 4E2C 6E87 9329 8290`. Then copy the lines.

## Tests

`cargo test --package tor-tests`. One test: `cargo test --package tor-tests --test network <name>`.
You need `openssl`. On Windows, Git brings it.

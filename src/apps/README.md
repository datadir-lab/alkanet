# Apps

## Purpose

Programs that put the slices together. They contain no rules of their own.

## Public interface

- `desktop`: `alkanet [folder]` is the app for Windows, macOS and Linux. It saves chats in the folder, or in the
  usual place of the system. It starts itself again to decode a picture
  ([ADR-0041](../../docs/adr/0041-pictures-are-decoded-in-their-own-program.md)).
- `relay`: `alkanet-relay [host:port]` holds messages in memory, and prints the address that people enter. Its secret
  key is in `ALKANET_RELAY_KEY`. `alkanet-relay new-key` prints a new one.
- `cli`: `alkanet-cli <name> <relay> [folder]` is a client for tests and scripts. Its help lists the commands.
  With a folder, it asks for a passphrase and saves chats there.

## Rules

- An app may use any slice. No slice may use an app.
- An app starts in private mode if the relay has an onion address. Leaving it needs a confirmation.
- An app says plainly what it does not protect, such as the IP address on a direct route.
- Nothing about people, messages or addresses is written to a log.

## Tests

`cargo test --package e2e-tests --test processes` runs the real programs.
`cargo test --package alkanet-apps-desktop` uses the desktop app through its screen, without a window.

To look at a screen: `cargo run --package alkanet-apps-desktop --features tools -- --snap screen.png`.

# Apps

## Purpose

Programs that put the slices together. They contain no rules of their own.

## Public interface

- `desktop`: `alkanet` is the app for Windows, macOS and Linux.
- `relay`: `alkanet-relay [host:port]` holds messages in memory.
- `cli`: `alkanet-cli <name> <relay>` is a client for tests and scripts. Its help lists the commands.

## Rules

- An app may use any slice. No slice may use an app.
- An app says plainly what it does not protect, such as the IP address on a direct route.
- Nothing about people, messages or addresses is written to a log.

## Tests

`cargo test --package e2e-tests --test processes` runs the real programs.
`cargo test --package alkanet-apps-desktop` uses the desktop app through its screen, without a window.

To look at a screen: `cargo run --package alkanet-apps-desktop --features tools -- --snap screen.png`.

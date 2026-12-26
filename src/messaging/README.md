# Messaging

## Purpose

One-to-one chats: contacts, messages, and the work needed to deliver them.

## Public interface

- `Client`: one person's device. `invite`, `accept`, `write` and `set_mode` are what a person can do.
- `Client::due` and `Client::answer`: how an app moves messages. It sends each `Request` over the route it
  names, and passes back the answer, or `None`. Calling `due` regularly also repeats what failed.
- `Contact`, `Message` and `State`: what to show.
- `ui`: the chat screens. `Screen` holds what is shown, and an app gives it a `Backend`.
- `adapters/driver`: `Device` does that work in the background, with threads and a real clock.

## Rules

- No I/O, clock or randomness. The app passes them in, so tests can simulate days in milliseconds.
- Requests may be lost, repeated or answered late. Each message is still shown once, and in order.
- A request names its route. Using a weaker one instead breaks
  [ADR-0013](../../docs/adr/0013-messages-wait.md).
- A damaged or forged envelope is counted and skipped. It never blocks the ones behind it.

## Tests

`cargo test --package alkanet-messaging-core` for single rules, and `cargo test --package e2e-tests` for
whole conversations and the driver.

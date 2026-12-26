# Routes

## Purpose

Decides which route may carry a message, and lets it wait when none may.

## Public interface

- `Mode`: how messages travel, ordered by protection.
- `Queue`: waiting messages with the protection each one needs.

## Rules

- Messages wait instead of using a weaker route ([ADR-0013](../../docs/adr/0013-messages-wait.md)).
- The protection of a waiting message can be raised, never lowered.
- Adapters report failure. They never try another route themselves.

## Tests

`cargo test --package alkanet-routes-core`

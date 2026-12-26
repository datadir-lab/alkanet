# Identity

## Purpose

How people find each other without accounts, phone numbers or a directory.

## Public interface

- `Invite`: lets one person write to us. `to_text` and `from_text` turn it into a line of text and back.

## Rules

- An invite works for one person, and the mailbox in it is used for nobody else.
- Whoever sees an invite first can use it, so it needs a trusted channel. People compare safety numbers
  afterwards to be sure.

## Tests

`cargo test --package alkanet-identity-core`

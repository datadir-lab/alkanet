# Relays

## Purpose

Holds envelopes until their reader comes online.

## Public interface

- `Mailboxes`: the state of a relay. `answer` takes an encoded request and returns the response.
- `Request` and `Response`: the protocol, for clients and other relay software.
- `Secret`: opens a mailbox for reading.

## Rules

- A relay knows no people, chats or accounts, and cannot read messages.
- It does not say whether a mailbox is missing or the secret is wrong.
- An envelope stays until its reader confirms it or it expires.
- Every relay has limits. Without them, one person could fill it.

## Tests

`cargo test --package alkanet-relays-core`

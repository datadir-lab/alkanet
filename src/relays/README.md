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
- Numbers of envelopes never repeat, so that an old request cannot delete a new envelope.
- A card is shown to everyone who knows the address. Clients check who signed it, not the relay.
- An envelope stays until its reader confirms it or it expires.
- Every relay has limits. Without them, one person could fill it.

## Tests

`cargo test --package alkanet-relays-core`

# Relays

## Purpose

Holds envelopes until their reader comes online, and joins the two sides of a call.

## Public interface

- `Mailboxes`: the state of a relay. `answer` takes an encoded request and returns the response.
- `Request` and `Response`: the protocol, for clients and other relay software.
- `Secret`: opens a mailbox for reading.
- `Meetings`: the calls of a relay. Two connections with the same one-time `Token` meet, and `frame` checks each
  frame before it is copied ([ADR-0061](../../docs/adr/0061-calls-go-through-tor-with-a-constant-size.md)).

## Rules

- A relay knows no people, chats or accounts, and cannot read messages.
- It does not say whether a mailbox is missing or the secret is wrong.
- Numbers of envelopes never repeat, so that an old request cannot delete a new envelope.
- A card is shown to everyone who knows the address. Clients check who signed it, not the relay.
- An envelope stays until its reader confirms it or it expires.
- Every relay has limits. Without them, one person could fill it.
- A meeting token works once and waits at most 5 minutes. Every frame of a call has one size, and the relay cannot
  read it. Calls are kept only in memory.

## Tests

`cargo test --package alkanet-relays-core`

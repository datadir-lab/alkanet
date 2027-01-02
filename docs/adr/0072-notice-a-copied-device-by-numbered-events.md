# 0072. Notice a copied device by numbered events

- **Status:** Accepted
- **Date:** 2027-01-02
- **Enforced by:** `copied_devices_are_noticed_by_numbered_events`, `every_event_with_lists_is_numbered`,
  `the_chain_hash_is_sha_256_beside_the_sessions`

## Context

Whoever copies a device's folder and learns its passphrase can run a second copy of the device, with the same keys
and sessions (T06). Putting back older files looks exactly the same (T05). Signal's sessions do not notice either:
both copies hold the same ratchet, so their messages often use the same message key, and the reader's library
drops the second as a repeat, which the app ignored. The owner decided (#106): each device numbers its messages to
each contact, with a hash of the previous one, at app level, with Signal's library unchanged (ADR-0016).

## Decision

- Event version 3 is version 2 with a chain: an 8-byte number and the 32-byte hash of the author's previous event
  in the same chain (`docs/protocol/message-format.md`). A chain is one author device to one reader account: a
  contact's, or our own for the events between our devices. Version 3 is written wherever version 2 was; versions
  1 and 2 are still read.
- Numbers start at 1 and rise by 1. The number is taken before sealing and saved with the sealed event, and a retry
  sends the same sealed bytes, so it never takes a new number. The hash is SHA-256 over a fixed label and the
  event without its padding. The crypto interface gets a `Hasher`, because only the crypto slice may use hash
  crates (ADR-0016); the Signal adapter implements it with the SHA-256 it already uses, and no session changes.
- The reader keeps, per author device, the highest number and the hashes of the last 256 numbers, and per session
  a 16-byte hash of the last 256 envelopes opened. A fork is: two hashes for one number; an event whose previous
  hash differs from the kept hash before it, or from what the kept event after it names; a version 1 or 2 event
  from a device that wrote version 3; or a repeated message key whose envelope bytes differ from those opened.
  Gaps, late events and the same bytes again from a relay never warn.
- A fork in a contact's chat blocks it with a lasting warning, until the person uses "I asked them, unblock". A new
  fork blocks again. A fork in the events of one of our own devices shows a lasting warning in the device list and
  in every chat that the copy wrote to; nothing is blocked there yet (removing the device is separate work).
- A new session with a device, for example after the contact deleted the chat and came back, starts its chain
  anew.
- What the client seals while it prepares requests, such as receipts, leaves only after it is saved. Otherwise a
  crash would make the session seal other bytes with the same message key, which looks like a copy. A repeated
  key says nothing while no envelope of that device is kept, as in records from before this version.

## Consequences

- A copy is noticed only when both copies write to the same contact or to our own devices. A copy that only reads,
  or writes only to contacts that the original never writes to, is not noticed.
- Putting back an old backup is noticed like a copy and blocks chats; the warnings name it as a possible cause.
  The owner side, "this was me, I restored it", is follow-up work.
- Each event costs 40 bytes and one SHA-256. A receipt holds nine IDs instead of ten, so that it stays in the
  smallest padding. The reader keeps about 24 KB per author device.
- A contact learns how many events we sent them, which they mostly see anyway. Numbers are per reader account, so
  they link no chats. Numbers and hashes stay inside the encryption and out of logs.
- A relay that sends an envelope again after 256 newer ones from the same device, or one opened before this
  version, would look like a copy. Relays delete what was delivered, so this needs a misbehaving relay.

## Alternatives

- Numbers inside Signal's sessions: would change Signal's library, against ADR-0016.
- One chain per author device for all readers: links chats, because every contact would see the same counter.
- A short hash: a copy could craft a second event with the same hash.
- Ignoring repeated message keys, as before: copies that continue the same session would mostly go unnoticed.

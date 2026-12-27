# Message format, version 1

Numbers are big-endian. "Sized" means a 4-byte length followed by that many bytes. Whatever does not match
exactly is rejected. The reference is `src/envelope/core`, and its `tests/vectors.rs` holds examples.

## Event

Seen only by members of a chat.

| Field | Bytes |
|---|---|
| Version, `1` | 1 |
| Event ID, random | 16 |
| Time in milliseconds since 1970, set by the sender | 8 |
| Kind | 1 |
| Fallback text for versions that do not know the kind. Empty for the kinds below | sized |
| Content | sized |

| Kind | Content |
|---|---|
| 1, text | UTF-8, at most 60,000 bytes |
| 2, delivered | IDs of the events that arrived, at least one |
| 3, hello | Address for answers (32 bytes), its relay (sized), chosen name (sized, may be empty) |
| 6, name | What the author calls themselves from now on, UTF-8, at most 400 bytes. Empty to say none. Ignored if a newer one is known |
| 7, suggestion | Number (16 bytes), name of someone to meet (sized, at most 400 bytes), their invite (sized, at most 16,384 bytes). The invite is empty if they are asked later |
| 8, agreement | Number of the suggestion (16 bytes), 4 zeros, invite for the other person (sized) |

Before encryption, the event gets a 4-byte length in front and zeros behind, up to 256, 1,024, 4,096,
16,384 or 65,536 bytes.

## Envelope

Seen by relays and everyone else who carries it. At most 80,000 bytes.

| Field | Bytes |
|---|---|
| Version, `1` | 1 |
| Address of the mailbox | 32 |
| Expiry in milliseconds since 1970 | 8 |
| Sealed message | sized |

## What a carrier can learn

- The address, which stays the same for one contact in one direction. Single-use tags are planned in
  [#85](https://github.com/datadir-lab/alkanet/issues/85).
- When an envelope was dropped off, when it expires, and its size. The size shows the size class, and
  whether it starts a new session.

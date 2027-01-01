# Message format, versions 1 and 2

Numbers are big-endian. "Sized" means a 4-byte length followed by that many bytes. Whatever does not match
exactly is rejected. The reference is `src/envelope/core`, and its `tests/vectors.rs` holds examples.

## Event

Seen only by members of a chat.

| Field | Bytes |
|---|---|
| Version, `1` or `2` | 1 |
| Event ID, random | 16 |
| Time in milliseconds since 1970, set by the sender | 8 |
| Version 2 only: the term and list number that the author knows of the reader's account | 8 + 8 |
| Version 2 only: the term and list number of the author's own newest list | 8 + 8 |
| Kind | 1 |
| Fallback text for versions that do not know the kind. Empty for the kinds below | sized |
| Content | sized |

Version 2 is written to contacts whose account the author knows. Version 1 is written before that, and both
are read. A reader who sees that the author knows an older list of theirs sends its proof again (kind 5), at most
once a day per contact. A newer number of the author's own list only makes the reader wait for that proof: a
number alone never changes what anyone knows. Versions before 2 reject version 2 events.

| Kind | Content |
|---|---|
| 1, text | UTF-8, at most 60,000 bytes |
| 2, delivered | IDs of the events that arrived, at least one |
| 3, hello | Address for answers (32 bytes), its relay (sized), chosen name (sized, may be empty) |
| 6, name | What the author calls themselves from now on, UTF-8, at most 400 bytes. Empty to say none. Ignored if a newer one is known |
| 7, suggestion | Number (16 bytes), name of someone to meet (sized, at most 400 bytes), their invite (sized, at most 16,384 bytes). The invite is empty if they are asked later |
| 8, agreement | Number of the suggestion (16 bytes), 4 zeros, invite for the other person (sized) |
| 9, piece of a picture | ID of the picture (16 bytes), number of this piece counted from 0 (1 byte), number of pieces (1 byte, at most 16), then 1 to 60,000 bytes of the picture |
| 10, piece of a recording | Like 9 |
| 11, answer | ID of the message (16 bytes), then the text, UTF-8, at most 60,000 bytes |
| 12, reaction | ID of the message (16 bytes), then one sign, UTF-8, at most 32 bytes. Empty to take it back |
| 13, change | ID of the message (16 bytes), then the new text, UTF-8, at most 60,000 bytes |
| 14, taken back | ID of the message (16 bytes) |
| 15, timer | How long the author wants new messages to stay (1 byte): 0 for ever, 1 a day, 2 a week, 3 for 90 days |
| 16, disappearing message | How long it stays (1 byte, 1 to 3), its kind (1 byte, only 1, 9, 10, 11, 17 or 18), then the content of that kind |
| 17, opens once | Kind (1 byte, only 9 or 10), then the content of that kind. It can be inside a disappearing message, and nothing else can be inside it |
| 18, forwarded | Kind (1 byte, only 1, 9 or 10), then the content of that kind. The author did not write it, and does not say who did. It can be inside a disappearing message |
| 19, picture of the author | A JPEG, 0 to 60,000 bytes, for this contact only. Empty to ask them to forget it. Ignored if a newer one is known. Always padded to 65,536 bytes, and never inside 16, 17 or 18 (ADR-0062) |
| 20, call | An offer, answer or hang-up of a call, 1 to 128 bytes, see below. Older versions ignore it |

A text is a place if it is `geo:`, the degrees north, a comma and the degrees east, both with exactly five decimals and
"-" for south and west. One line with a name can be before it. Anything else is an ordinary text.

A call message starts with its kind and the call ID (16 random bytes). An offer (`1`) then has the caller's secret (32)
and the meeting token for the relay (32); an answer (`2`) has the other side's secret (32); a hang-up (`3`) has nothing
more. Only an accepted contact who is allowed to call can ring, and nothing is sent back for ringing (ADR-0069). The
reference is `src/calls/core`.

A picture is shown under its own ID, and one "delivered" with this ID confirms all of it. Pieces that contradict earlier
ones are ignored.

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

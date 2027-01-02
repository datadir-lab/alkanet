# Message format, versions 1 to 3

Numbers are big-endian. "Sized" means a 4-byte length followed by that many bytes. Whatever does not match
exactly is rejected. The reference is `src/envelope/core`, and its `tests/vectors.rs` holds examples.

## Event

Seen only by members of a chat.

| Field | Bytes |
|---|---|
| Version, `1`, `2` or `3` | 1 |
| Event ID, random | 16 |
| Time in milliseconds since 1970, set by the sender | 8 |
| Versions 2 and 3: the term and list number that the author knows of the reader's account | 8 + 8 |
| Versions 2 and 3: the term and list number of the author's own newest list | 8 + 8 |
| Version 3 only: the number of the event in its chain | 8 |
| Version 3 only: the hash of the author's event before it in the same chain, or 32 zero bytes | 32 |
| Kind | 1 |
| Fallback text for versions that do not know the kind. Empty for the kinds below | sized |
| Content | sized |

Version 2 is written to contacts whose account the author knows. Version 1 is written before that, and both
are read. A reader who sees that the author knows an older list of theirs sends its proof again (kind 5), at most
once a day per contact. A newer number of the author's own list only makes the reader wait for that proof: a
number alone never changes what anyone knows. Versions before 2 reject version 2 events.

Version 3 adds a chain (ADR-0072) and is written wherever version 2 was: to contacts whose account the author
knows, and between the devices of one account, which name their own list twice. A chain is one author device to
one reader account. Its numbers start at 1 and rise by 1 with each event; a retry sends the same sealed bytes, so
it keeps its number. The hash is SHA-256 over the text `alkanet event chain 1` and then the event without its
padding (the bytes after the 4-byte length). The reader keeps the hashes of the last 256 numbers of each author
device, and the first 16 bytes of the SHA-256 of the last 256 envelopes opened from it, after the text `alkanet
opened envelope 1`. Two hashes for one number, an event that names another hash before it than the one kept, a
version 1 or 2 event from a device that wrote version 3, or a message key used again with other envelope bytes
mean that the device runs twice. Gaps never do. Versions before 3 reject version 3 events. A receipt (kind 2) holds
at most nine IDs, so that it stays in the smallest padding.

| Kind | Content |
|---|---|
| 1, text | UTF-8, at most 60,000 bytes |
| 2, delivered | IDs of the events that arrived, at least one |
| 3, hello | Address for answers (32 bytes), its relay (sized), chosen name (sized, may be empty) |
| 4, hello with account | Address for answers (32 bytes), its relay (sized), chosen name (sized, may be empty), the author's account introduced to the reader (sized) |
| 5, account | The author's account, or news about it: its proof, introduced to the reader |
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
| 20, device invite | The device it is for (33 bytes), how often it was passed on (1 byte, at most 2), the account that the author's device claims (sized), the relay (sized) and mailbox (32 bytes) where the author's device receives from the receiver, then the author's invite keys (sized, empty in the answer on the new session). The receiver starts a session only if the keys belong to a device in the signed list of that account, and only if its own identity is the lower one. A device that is not the receiver passes it on to the device it is for, or to a device of that account with which it has a session |
| 21, copy for own devices | The chat it belongs to (33 bytes, the device identity met first), the kind (1 byte, only 1, 9 to 18), then the content of that kind. Only from the author's own listed devices. It is shown in that chat as sent by the author, once per event ID |
| 22, contact added | The chat (33 bytes), the name that the author gave the contact (sized), the contact's account (sized, what `identity` saves, at most 599,999 bytes: as long as the longest account in parts), then when the author met the contact (8 bytes, milliseconds since 1970 by the author's clock). Sent in parts of kind 28 when it does not fit one event. Only from the author's own listed devices, whole or in parts. A receiver that deleted the chat later than that ignores it |
| 23, call | An offer, answer or hang-up of a call, 1 to 128 bytes, see below. Older versions ignore it |
| 24, read | The chat (33 bytes), the count (8 bytes, at most 256), then that many message IDs (16 bytes each) that the author looked at. Only from the author's own listed devices. The receiver counts them as read, also those that arrive later |
| 25, settings | The chat (33 bytes), one setting: 1 private mode (1 byte, 0 or 1), 2 the author's name for the contact (sized, at most 400 bytes), 3 the labels (1 byte, as saved) or 4 read receipts allowed (1 byte, 0 or 1), then its version: the count (1 byte, at most 5) and that many pairs of a device identity (33 bytes) and a counter (8 bytes), sorted by identity, each once. Only from the author's own listed devices. The receiver takes a newer version, ignores an older or equal one, and for concurrent ones takes private mode, receipts off, and else the value of the higher device |
| 26, forgotten | The chat (33 bytes), then when the author deleted it (8 bytes). Only from the author's own listed devices. The receiver deletes the chat too |
| 28, part of an account | ID of the whole (16 bytes), SHA-256 of the whole (32 bytes), number of this part counted from 0 (1 byte), number of parts (1 byte, 2 to 10), then 1 to 65,376 bytes of the whole. The whole is a kind (only 4, 5 or 22) followed by its content. Always padded to 65,536 bytes, and never inside 16, 17 or 18 |

Kinds 20 to 22 and 24 to 26 are sent only to accounts with more than one device, which older versions cannot have.

A text is a place if it is `geo:`, the degrees north, a comma and the degrees east, both with exactly five decimals and
"-" for south and west. One line with a name can be before it. Anything else is an ordinary text.

A call message starts with its kind and the call ID (16 random bytes). An offer (`1`) then has the caller's secret (32)
and the meeting token for the relay (32); an answer (`2`) has the other side's secret (32); a hang-up (`3`) has nothing
more. Only an accepted contact who is allowed to call can ring, and nothing is sent back for ringing (ADR-0069). The
reference is `src/calls/core`.

A picture is shown under its own ID, and one "delivered" with this ID confirms all of it. Pieces that contradict earlier
ones are ignored.

A hello, an account or a contact added (kind 22) that does not fit one event is sent in parts of kind 28, each its
own event with its own ID. One that fits is sent as kind 4, 5 or 22, as before. A reader joins the parts:

1. It keeps each part in memory only, never saved, and joins at most one whole per contact (a part of another
   whole replaces it), at most 4 from senders who are not contacts yet, and at most 16 in total (the oldest goes
   first). An own listed device may have several wholes at once, because it tells about every contact in a row;
   they count under the same 16. A whole that is not complete after 24 hours is dropped. Dropping a whole from a
   stranger forgets its session; from a contact or an own device, never.
2. A part that contradicts an earlier one of the same whole (another hash, another number of parts, or other bytes
   for the same number) drops the whole, as RFC 5722 does for overlapping fragments. The same part twice is harmless.
3. A whole whose SHA-256 does not match, that is not kind 4, 5 or 22, or that is too long, is dropped: longer than
   600,000 bytes for kinds 4 and 5, or 600,449 bytes for kind 22 (the longest account, and around it the chat, a
   name of at most 400 bytes, two sizes and the time).
4. A complete whole is handled exactly as a kind 4, 5 or 22 event that arrived in one piece, with the same checks.
   A kind 22 counts only from an own listed device; from anyone else it is dropped and counted as unreadable. The
   hash proves nothing about the account.
5. The first part of a hello from a stranger starts the session, whichever part it is, and the invite waits for the
   others.

Versions that do not know kind 28 ignore it, because its fallback text is empty.

Before encryption, the event gets a 4-byte length in front and zeros behind, up to 256, 1,024, 4,096,
16,384, 32,768 or 65,536 bytes, always the smallest that holds it (a picture of the author
always 65,536). An event of any other size, or with padding that is not zero, is rejected, so
that every event has one form.

## Envelope

Seen by relays and everyone else who carries it. At most 80,000 bytes.

| Field | Bytes |
|---|---|
| Version, `1` | 1 |
| Address of the mailbox | 32 |
| Expiry in milliseconds since 1970 | 8 |
| Sealed message | sized |

## Group members

The member list of a group ([ADR-0056](../adr/0056-small-groups-send-one-copy-to-each-member.md)) is a list of
signed changes, each naming the changes it follows. No message carries it yet; later parts send it to members. A
key is 1 byte of length (1 to 255) and the key. Numbers are big-endian.

| Field of a list | Bytes |
|---|---|
| Version, `1` | 1 |
| Number of changes, at most 1,024 | 2 |
| Changes | sized |

| Field of a change | Bytes |
|---|---|
| Group ID | 16 |
| Change ID, chosen by its author | 16 |
| Kind: `0` create, `1` invite, `2` agree, `3` remove, `4` leave | 1 |
| Invite: key of the invited person, role (`0` owner, `1` admin, `2` moderator, `3` member) | sized |
| Agree: key of the inviting author, ID of the invite | sized |
| Remove: key of the removed member | sized |
| Number of parents, at most 32 | 1 |
| Each parent: key of its author, its change ID, in ascending order | sized |
| Number of signatures, 1 to 3 | 1 |
| Each signature: key, 2 bytes of length (1 to 8,192), the signature | sized |

The author signs first; other signers follow in ascending order of their keys, each once. Every signer signs
`alkanet group change 1`, the change up to its signatures, and the key of the author. A change is named by its
author and its ID. Anything out of order, out of range, or with bytes left over is rejected, so that a list has one
form. The decoder is fuzzed with the target `members`.

## What a carrier can learn

- The address, which stays the same for one contact in one direction. Single-use tags are planned in
  [#85](https://github.com/datadir-lab/alkanet/issues/85).
- When an envelope was dropped off, when it expires, and its size. The size shows the size class, and
  whether it starts a new session.

## Fuzzing

Envelopes, events and group member lists come from anyone, so their decoders are fuzzed (ADR-0064). For any bytes, decoding
must not panic, hang or allocate much more than its input, and what decodes must encode to the same bytes.
An event must also encode to a size class. Only an event from a newer version may fail to encode.

- `cargo test --package fuzz-checks` runs these checks on the vectors, every truncation and one-byte change
  of them, and seeded random bytes. The gate runs it on every pull request.
- `cargo xtask fuzz envelope --seconds 600`, `cargo xtask fuzz event` or `cargo xtask fuzz members` runs libFuzzer, 60 seconds by
  default. It needs rustup, the nightly pinned in `tests/fuzz/rust-toolchain.toml`, `cargo-fuzz` and a C++
  compiler, and runs on Linux for now.
- The seeds in `tests/fuzz/corpus/<target>` are the bytes of the vectors. New inputs stay in
  `tests/fuzz/target`.
- An input that fails is saved in `tests/fuzz/artifacts/<target>`. Copy it to
  `tests/fuzz/regressions/<target>`, add a named test that reads it, then fix the decoder.

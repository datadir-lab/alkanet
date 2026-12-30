# 0054. Pictures are read when they are needed

- **Status:** Accepted
- **Date:** 2026-12-30
- **Enforced by:** `pictures_are_read_when_needed`

## Context

ADR-0040 keeps pictures and recordings in memory while the app runs, like all messages. A chat with 300 large photos
then holds 288 MB, on every device and from the moment the app opens. Low-end phones cannot afford that, and the
bytes are of no use until someone looks.

## Decision

This narrows ADR-0040: "Pictures are in memory while the app runs" becomes "Only what describes a picture or recording
is in memory. Its pieces are read from the disk when needed."

- In memory: the kind, the number of pieces, and which pieces arrived. No bytes.
- A new piece stays in memory until it is saved. Then only the store has it.
- `Store::read` reads one record. The app reads the pieces of a picture to show, play, forward or open it, never in
  the drawing code. `core` lists the places and does no I/O (ADR-0011).
- Opening once (ADR-0046) reads first and erases after, under one lock. If the read fails, nothing is erased.
- Each account reads only its own places (ADR-0038). A forgotten chat or a locked app reads nothing.
- The saved format does not change. The disk still opens every row once when it opens, because a sealed row hides its
  place (ADR-0021), and drops the bytes of pieces right away.

## Consequences

- Memory no longer grows with the pictures in the chats. Measured for 300 pictures of 960 kB on the CI Linux runner
  (`cargo xtask measure`): the records that the disk returns hold 0 bytes, and memory does not grow when the app opens.
  Before, the records held all 288 MB, and memory grew by 329 MB (measured locally, because `main` had no measurement).
- The database keeps at most 4 MB of its file in memory. Its default cache would keep the sealed pictures that were
  read when the app opened.
- Opening still decrypts every piece once. It took 0.12 s for those 300 pictures on the CI runner. A faster start needs
  pieces in a table of their own, which changes saved data and needs a decision of its own.
- Showing a picture waits for a read of up to 16 rows in the background.

## Alternatives

- **Pieces in their own table, found without opening them.** Not now: it changes the saved format and needs a migration.
- **A clear marker on piece rows.** Rejected: the disk would show which rows are pictures.
- **Files next to the database, like other messengers.** Rejected for now: a second kind of storage to seal and to
  delete reliably.

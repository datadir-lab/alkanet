# 0059. A new passphrase gives every chat a new key

- **Status:** Accepted
- **Date:** 2026-12-30
- **Enforced by:** `attacks_with_an_old_passphrase_are_tested`

## Context

ADR-0021 seals saved data with a random key for each drawer, and seals those keys with a key made from the
passphrase. People change a passphrase because someone may know it. An old copy of the key file can stay on the disk,
in a backup, or with whoever copied it. If a change only sealed the same drawer keys again, as most programs do, that
copy and the old passphrase would still open every chat. Sealing the rows again in place does not help either: the
database does not erase freed pages, so the old rows would stay in the live file.

## Decision

This narrows ADR-0021.

- A new passphrase gives every drawer, also the one of the device, a new random key.
- Every row is copied into a new database, sealed with the new keys under the same number. The new database then
  replaces the old one. The live database holds nothing that the old keys open.
- Only the key file says how far a change got. While a change is not finished, the key file is sealed with the new
  passphrase and also holds the old keys (version 2). Then the next unlock puts the new database in place, and saves
  the key file again without the old keys (version 1).
- Until the new keys are saved, the old passphrase opens everything, and a copy that was left behind is deleted at
  the next unlock. After that, only the new passphrase opens the chats. A power failure at any moment loses nothing.
- A wrong current passphrase, a short new one, or a repeat that differs writes nothing. A full disk keeps the old
  state and deletes the copy.
- The form asks for the new passphrase twice, says that nobody can reset it, and says that old copies can survive on
  the disk.

## Consequences

- A change needs free space as large as the database, and takes about one second for each 150 MB on a laptop.
- Saves of both accounts wait while the chats are copied.
- Old blocks on flash storage, in file-system journals and in backups survive. The old passphrase opens them, but
  nothing that is in use after the change. Programs cannot erase them.
- Someone who forgets the new passphrase right after a change loses everything, as after any other change.

## Alternatives

- **Seal the same keys with the new passphrase.** Rejected, because an old key file would open every chat.
- **Seal the rows again in place.** Rejected, because their old versions stay in free pages of the database.
- **Erase free pages, as SQLCipher's `secure_delete` does.** Not available in our database, and flash storage would
  keep the old blocks anyway.

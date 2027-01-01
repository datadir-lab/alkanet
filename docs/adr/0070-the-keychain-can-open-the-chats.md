# 0070. The keychain can open the chats

- **Status:** Accepted
- **Date:** 2027-01-01
- **Enforced by:** `only_the_keychain_adapter_reaches_the_keychain`, `attacks_with_the_keychain_are_tested`,
  `attacks_on_a_locked_app_are_tested`

## Context

ADR-0021 seals saved data with keys that a key made from the passphrase seals in turn, and rejected keeping keys
in the system's keychain. People asked to open the app without typing the passphrase each time (#100). Windows,
macOS and the Secret Service on Linux keep secrets for an account of the computer, and unlock them when the person
logs in.

## Decision

This amends ADR-0021, and keeps ADR-0049.

- The person can turn on "Open with this computer's keychain" in the lock settings. Only the passphrase turns it on.
  The switch warns that anyone who can use the computer account can then open the chats, and that someone at the
  computer can restart the app to open them.
- A slot, as in LUKS: a random 32-byte key lives in the keychain, under the service `alkanet` and a random 16-byte
  name. The file `keys.system` holds that name and the passphrase key sealed with the random key (AES-256-GCM-SIV),
  tied to the place `alkanet system unlock v1` and the header of the key file. The passphrase key never leaves the
  vault crate.
- The keychain alone opens nothing without the file, and deleting the file revokes the slot even if the keychain
  refuses to delete. Turning it off deletes the file first, then the entry.
- The keychain opens the chats only when the app starts. After a lock, only the passphrase opens them (ADR-0049), and
  the app does not read the keychain.
- Any failure at the start (no entry, a locked or refusing keychain, a damaged slot) shows the passphrase screen with
  a short note. The slot is never deleted because of a read error. If the keychain gave a key but the slot did not
  open, the passphrase writes the slot again.
- A new passphrase (ADR-0059) writes a new slot after the change. If the app stops in between, the old slot opens
  nothing, and the passphrase writes it again at the next start.
- Only `src/crypto/adapters/keychain` uses the keychain crates (`keyring-core` and one store for each system), and
  only the desktop app uses that adapter. Linux uses only the Secret Service, never the kernel's keys or a file; on
  macOS the login keychain, which iCloud does not copy. Without a keychain, the switch is not shown, and a sentence
  says why.
- Errors and logs say nothing about the slot, the name of the entry or the key.

## Consequences

- Malware with the person's account gets the chats at once, without waiting for the passphrase (T167).
- A copy of the disk together with a copy of the keychain opens the chats, until the passphrase changes (T168).
- macOS may ask again, or refuse, when an update changes the signature of the app. The passphrase then opens it.
- Copies of the keys made by the system libraries cannot be erased (T157).
- Not verified on a real keychain by the tests in CI. A test against the real keychain runs with `--ignored`.

## Alternatives

- **Keep the passphrase key itself in the keychain.** Rejected, because a synced or backed-up keychain would open
  the chats without the disk, and revoking would depend on the keychain deleting.
- **Let the keychain open a locked app too.** Rejected by the owner: then locking would protect nothing from someone
  at the computer.
- **The Secret Service through `zbus`.** Rejected for now, because it brings more crates and duplicate versions.
- **Ask for a fingerprint, a face or Windows Hello.** Later, once releases are signed.

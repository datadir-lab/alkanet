# 0021. Saved data is sealed, with one key for each chat

- **Status:** Accepted
- **Date:** 2026-12-26
- **Enforced by:** `only_the_disk_adapter_touches_files`

## Context

Someone who seizes a device should learn as little as possible. Messages must survive a crash at any point.
Deleting a chat must also delete what could decrypt its remains, because disks and databases keep old copies.

## Decision

- Only `src/messaging/adapters/disk` reads and writes files. It writes nothing that a `Vault` has not sealed.
- Every record is sealed with AES-256-GCM-SIV (RFC 8452), and tied to its place.
- Each chat has its own random key. Identity, unused invites and settings share another one.
- All keys are in one small file. A key made from the passphrase with Argon2id (RFC 9106: 64 MiB, 3 passes)
  encrypts it. A passphrase has at least 12 characters, and nobody can reset it.
- Deleting a chat first replaces the key file with one that lacks its key, and then deletes the records.
- A change is saved before anything that depends on it leaves the device. If saving fails, nothing is sent.
- The records are in a [redb](https://www.redb.org) database, which is written in Rust, has no dependencies,
  and lets tests interrupt every write.

## Consequences

- The files show when they changed, and roughly how many chats and messages there are, and how long.
- Someone who knows the passphrase and recovers an old key file from the disk can read chats that were
  deleted since. SSDs keep such copies for some time, and programs cannot prevent it.
- Someone who can write to the disk can put older files back. That is not noticed.
- An unlocked or hacked device is not protected. Keys are also in memory while the app is open.
- Deleting works for whole chats. Single messages need more, before disappearing messages can promise anything.
- A forgotten passphrase means that everything is lost.

## Alternatives

- **SQLCipher.** Rejected, because it brings a large library in C and OpenSSL, uses one key for everything,
  and is hard to interrupt in tests.
- **One encrypted file for everything.** Rejected, because every message would rewrite all of them.
- **Keys in the system's keychain.** Planned as an addition. Alone, it opens for everyone who can use the
  account, and not every Linux system has one.

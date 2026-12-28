# 0049. Locking closes the chats

- **Status:** Accepted
- **Date:** 2026-12-28
- **Enforced by:** `attacks_on_a_locked_app_are_tested`

## Context

People leave computers alone, or lend them. A lock that only covers the window leaves the keys in memory, and anybody
who gets around the cover sees everything.

## Decision

- Locking stops the client. Its keys, the chats and unsent texts are dropped, also while a request is on its way.
- Only the passphrase opens the chats again. There is no shorter code, because it could be guessed.
- The app locks when someone presses the button, or after five minutes or one hour without use. At first, it locks only
  by hand.
- A press after the pause is over locks the app, and is not counted as use. A computer that slept could otherwise be
  used by whoever wakes it.
- If changes cannot be saved, the app says so and stays open, because they would be lost.
- The list of chats can leave out what was written.
- These choices are saved with the private account and count for both accounts. Nobody is told.
- Tor goes on while the app is locked, because two of them cannot use one folder.

## Consequences

- A locked app receives nothing. Messages wait at the relays.
- Unsent texts and recordings are lost when the app locks.
- Copies of keys can stay in memory that the system has not used again.

## Alternatives

- **Cover the window and go on.** Rejected, because the keys would stay.
- **Lock after a pause from the beginning.** Rejected for now, because messages would stop without a visible reason.
- **The secure storage of the system.** Left for later. It differs on every system.
- **Stop screenshots.** Not possible on computers with our toolkit yet.

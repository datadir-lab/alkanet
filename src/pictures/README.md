# Pictures

## Purpose

Removes hidden data from pictures before they are sent, and decodes the ones that arrive without risking the chats.

## Public interface

- `Pixels`: a decoded picture. It can be shrunk and turned.
- `turn_of`: how a camera was held.
- `Job` and `Answer`: what the app asks the program that decodes, and what that says.
- `adapters/helper`: `Helper` starts that program for one picture. `clean` prepares a file of our own, and `show` decodes
  a picture from a chat. `start` is the only way to start it, on every system.
- `adapters/cage`: starts the program inside a job and an AppContainer on Windows, for `adapters/helper` only.

The program itself is part of the [desktop app](../apps/desktop/src/decoding.rs).

## Rules

- No decoder runs in the program that has the keys
  ([ADR-0041](../../docs/adr/0041-pictures-are-decoded-in-their-own-program.md)).
- The program is locked in before it reads a picture: on Linux by itself
  ([ADR-0055](../../docs/adr/0055-the-picture-decoder-is-locked-in-on-linux.md)), on Windows by the app that starts it
  ([ADR-0061](../../docs/adr/0061-the-picture-decoder-is-locked-in-on-windows.md)), on macOS in a sandbox that the app
  starts it in ([ADR-0058](../../docs/adr/0058-the-picture-decoder-is-locked-in-on-macos.md)). Only `adapters/cage` has
  `unsafe` code.
- Every answer is checked as if a dangerous picture had written it.
- Only pixels go into a picture that we send.
- Pictures travel inside the chat ([ADR-0040](../../docs/adr/0040-pictures-travel-inside-the-chat.md)).

## Tests

`cargo test --package alkanet-pictures-core --package alkanet-pictures-helper --package alkanet-pictures-cage`.
`cargo test --package alkanet-apps-desktop --test pictures` attacks the real program.

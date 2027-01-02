# Voice

## Purpose

Turns speech into bytes for a chat and back, without the size telling what was said.

## Public interface

- `encode`: whole seconds of sound. The rest of the last second is silent.
- `decode`: the sound again, or nothing if the bytes cannot be a recording.
- `seconds`: how long a recording is.
- `BlockEncoder`, `BlockDecoder`: sound in blocks of 20 ms for calls. Each block starts with what the decoder
  needs, so a lost block does not spoil the next.
- `levels`: how loud each part is, for the line that people see.

## Rules

- One second always takes 8,000 bytes. The size depends on the length and on nothing else.
- A block always takes 164 bytes, also in silence.
- Every possible content of the right length can be decoded, so a dangerous recording has nothing to break.
- Nothing about the device or the time is part of a recording.
- Only the [desktop app](../apps/desktop/src/sound.rs) uses the microphone
  ([ADR-0042](../../docs/adr/0042-voice-messages-have-a-constant-size.md)).
- Recordings travel inside the chat, like pictures
  ([ADR-0040](../../docs/adr/0040-pictures-travel-inside-the-chat.md)).

## Tests

`cargo test --package alkanet-voice-core`.

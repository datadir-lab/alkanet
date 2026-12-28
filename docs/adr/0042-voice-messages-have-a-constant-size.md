# 0042. Voice messages have a constant size

- **Status:** Accepted
- **Date:** 2026-12-28
- **Enforced by:** `only_one_place_uses_the_microphone`, `attacks_with_recordings_are_tested`

## Context

Common formats for speech use fewer bytes for silence and simple sounds. Researchers recognised known phrases in
encrypted calls from these sizes alone ([paper](https://www.cs.unc.edu/%7Efabian/papers/oakland08.pdf)). Decoders for
such formats are also large, and read what other people wrote. And a microphone that is on without a sign is what people
fear most.

## Decision

- Recordings use IMA ADPCM with 16,000 samples a second. One second always takes 8,000 bytes, and a recording is filled
  up with silence to whole seconds.
- The decoder is our own, because it is a short, public standard and no cryptography. Every content of the right length
  is a valid recording, so it runs inside the app.
- Recordings travel in pieces inside the chat, like pictures ([ADR-0040](0040-pictures-travel-inside-the-chat.md)). A
  piece says whether it belongs to a picture or a recording, and that cannot change later.
- The microphone is on only after a person pressed the button, and only while the chat for which it records is open. The
  screen shows it the whole time.
- A recording is only in memory until it is sent. It can be heard and deleted before.
- One file uses the microphone.

## Consequences

- A relay can guess how long someone spoke, but not what was said or whether anything was.
- Two minutes fit into a message. A format with a changing size could hold ten.
- The sound is like in a good phone call, not like music.
- A voice shows who is speaking to everyone who gets the message. It is no proof either, because voices can be imitated.
- Older versions of the app ignore voice messages.

## Alternatives

- **Opus with a constant bitrate.** It is about three times smaller. Rejected for now, because the encoders for Rust are
  large and young, and its decoder would need a program of its own.
- **Opus with a changing bitrate, filled up at the end.** Rejected, because the filling has to be large to hide anything.
- **Uncompressed sound.** Rejected, because only 30 seconds would fit.

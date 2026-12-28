# 0041. Pictures are decoded in their own program

- **Status:** Accepted
- **Date:** 2026-12-28
- **Enforced by:** `dangerous_pictures_stay_outside`, `attacks_with_pictures_are_tested`

## Context

Programs that decode pictures read complicated files from other people, and mistakes in them have been used to take over
phones without a single touch. Our own photos have the opposite problem: they carry the place, the camera and small
previews of what was cut away.

We measured decoding in the WebAssembly sandbox of [ADR-0019](0019-all-plugins-run-in-one-sandbox.md). A picture of
1280 × 960 pixels takes 1.4 seconds there, and about 0.03 seconds outside.

## Decision

- The app starts itself again for each picture. That program gets one picture and nothing else: no keys, no chats, no
  folder and no settings of the system. It ends after one answer.
- The app stops it when it takes too long, reads only as much as an honest answer can have, and checks the size.
- Decoders come from Rune, at the same pinned commit. They have no `unsafe` code and use no other outside crates.
- A picture from a chat has to look like one of ours: a JPEG with one scan and at most 1600 pixels on each side. Anything
  else is refused.
- Our own files can be JPEG or PNG. They are turned upright, made smaller, and encoded again from their pixels alone.

## Consequences

- The place, the camera, previews and colour profiles are gone. Photos with a wide range of colours look a little paler.
- What is visible stays visible. A street sign or a face still tells where and who.
- The system does not lock the program in yet. If a picture took it over, it could still read files or use the network
  like any program of the same person. Memory is limited by the decoder and not by the system.
- Systems that allow no second program, such as iOS, need another way.

## Alternatives

- **Decode in the WebAssembly sandbox.** Rejected, because every picture would take more than a second, and longer on
  old devices. It would lock the decoder in better.
- **Decode inside the app.** Rejected, because a mistake would be next to all keys and chats.
- **Accept every kind of picture in chats.** Rejected, because each kind needs another decoder.

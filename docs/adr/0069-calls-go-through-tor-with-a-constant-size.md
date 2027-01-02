# 0069. Calls go through Tor, with frames of one size at one pace

- **Status:** Accepted
- **Date:** 2026-12-31
- **Enforced by:** `calls_carry_their_rules_as_tests`, `calls_use_no_other_route`

## Context

People want to talk, not only write. For calls, the encryption is the easy part. The hard part is what a call shows
around it: the IP address, who calls whom, when, and for how long. Most messengers connect the two devices directly by
default, so each side sees the other's IP address, and offer relayed calls only as an option. Some relay all calls, but
then the relay sees the IP address and how long a call lasts. One messenger lets calls bypass its own Tor setting, which
our research names as the trap to avoid.

Tor carries voice: in a study of about 500,000 test calls over Tor, more than 85% had good quality and less than 400 ms
of delay ([PoPETs 2020](https://petsymposium.org/popets/2020/popets-2020-0063.php)). Those used exit paths. Our relays
are onion services, with about six hops on each side, so we expect 0.5 to 1 second of delay and must measure it. Tor
carries only TCP, so a lost packet delays the next ones.

Sound formats that use fewer bytes for silence and simple sounds let an observer recognise phrases in encrypted calls
([Oakland 2008](https://www.cs.unc.edu/%7Efabian/papers/oakland08.pdf)). RFC 6562 asks sensitive calls to use a constant
bitrate and to hide pauses.

## Decision

- **Who.** Only an accepted contact can ring ([ADR-0030](0030-people-agree-before-they-are-contacts.md)). Calls are off
  for each contact until the person allows them. An offer from anyone else is dropped, and the screen shows nothing.
- **The offer.** The offer, the answer and the hang-up are ordinary chat messages inside the Signal session. The offer
  carries a random call ID, 32 random bytes from the caller and a one-time meeting token for the relay. The answer
  carries 32 random bytes from the other side. Nothing about a call leaves the chat before the other side answers.
- **Ringing says nothing.** Ringing, declining and not being there send nothing back. A caller gives up after 5 minutes and
  sends a hang-up.
- **The route.** Both sides reach the relay's onion address, each on its own Tor lane
  ([ADR-0026](0026-tor-only-to-onion-relays.md)). There is no other route for calls. If Tor or the relay does not work,
  the call does not start and the screen says why. It never moves to a weaker route
  ([ADR-0013](0013-messages-wait.md)). A faster route without Tor is a later decision, after the delay is measured.
- **The relay.** Both sides meet at the relay of the one who is called: the caller writes there already, and the
  offer need not name it. It joins the two holders of one meeting token and copies frames both ways. It cannot read them. A token
  works once, and expires after 5 minutes without the other side. The relay limits frame size, pace, length and the number
  of open calls, and logs no token, time or party.
  The pace is a token bucket for each side: 75 frames a second on average and at most 750 at once (10 seconds), so
  that Tor holding frames back for a few seconds does not end a call
  (`a_call_survives_tor_holding_frames_back_for_three_seconds`).
- **The sound.** The IMA ADPCM of voice messages ([ADR-0042](0042-voice-messages-have-a-constant-size.md)), 16,000
  samples a second, 64 kbit/s. A frame holds 20 ms: a block of 164 bytes that starts with what the decoder needs, so a
  lost frame does not spoil the next one. On the way, a frame is an 8-byte counter, the sealed block and a 16-byte tag:
  188 bytes every 20 ms, about 75 kbit/s. Every frame has this size and leaves at this pace, also in silence.
- **The keys.** HKDF-SHA256 over both random secrets makes one key for each direction. AES-256-GCM-SIV seals each frame,
  with its counter as the nonce and as associated data. A frame is played only if its counter is newer than the last
  one played, so old, repeated and late frames are dropped rather than waited for. Keys live only in memory during the
  call and are erased at its end. We chose AES-256-GCM-SIV over ChaCha20-Poly1305 because the app already uses it
  ([ADR-0021](0021-saved-data-is-sealed.md)), and because a repeated nonce, for example after a bug, shows only that two
  frames were equal instead of breaking the key.
- **The microphone.** It is on only during an accepted call, and the screen shows it the whole time. One file uses it
  (ADR-0042).
- **Desktop first.** The first version is for the desktop app, between two people. Video and group calls come later,
  each with its own decision.
- **Ringing lasts 5 minutes.** A quiet mailbox is looked into only every 1 to 2 minutes in fast mode and every 2 to 4
  minutes in private mode (ADR-0057). So an offer may arrive minutes after the caller started, and rings if it is
  younger than 5 minutes. Looking more often for contacts with calls would be faster, but costs data and lets a relay
  link one person's mailboxes; the owner chose the longer ringing.

## Consequences

- A call can start ringing up to 4 minutes after the caller started, and the caller hears ringing that long.
- The contact never learns our IP address, and neither does the relay.
- The relay sees that a call happens, when, and how long it lasts, also through Tor. The constant size hides words,
  not the length of a call. Someone who watches the whole network can still match the two sides by their timing.
- Delay is higher than in other messengers. We measure it on the private Tor network
  ([ADR-0028](0028-private-mode-is-tested-with-the-real-tor.md)) and report it.
- A call costs the relay about 150 kbit/s.
- Older apps ignore call messages, and older relays refuse the new request.
- Rules are tested in `src/calls/core`, attacks on frames with the real keys in `src/crypto/adapters/calls`.

## Alternatives

- **Direct calls between the devices.** Fastest, but each side sees the other's IP address, and about a third of
  networks need extra servers anyway. Rejected: it breaks what the app promises.
- **A per-call choice of a faster route without Tor.** The contact still would not see the IP address, but the relay
  would. Deferred to its own decision, after the delay over Tor is measured.
- **Opus with a constant bitrate.** Three to four times smaller. Deferred, for the reasons of ADR-0042; video calls will
  ask again.
- **A changing bitrate.** Rejected: packet sizes reveal phrases.
- **A mixnet that hides who calls whom.** It adds about a second of delay and needs a network we do not have
  ([Yodel, SOSP 2019](https://dspace.mit.edu/handle/1721.1/137800)). Out of scope.

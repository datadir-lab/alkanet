# 0056. We choose who sees our picture

- **Status:** Accepted
- **Date:** 2026-12-31
- **Enforced by:** `attacks_with_pictures_of_people_are_tested`

## Context

[ADR-0036](0036-we-choose-who-knows-our-name.md) lets us choose for each contact whether they know our name, and says
that pictures will follow the same rules. Other messengers send a picture to everyone at once, or keep a copy on a
server. Alkanet has no profile server, so the picture has to travel inside the chat
([ADR-0040](0040-pictures-travel-inside-the-chat.md)).

## Decision

This extends ADR-0036 and ADR-0040.

- Nobody gets our picture by itself. We give it to one contact at a time, and can take it back.
- Changing our own picture tells nobody. The app shows for each contact which of our pictures they have: none, a
  version, or unknown for contacts from before.
- Each account has its own picture ([ADR-0038](0038-public-addresses-show-weekly-keys.md)). The public account
  never sends the picture of the private one.
- The picture travels as one event of kind 19: a JPEG of at most 60,000 bytes, or nothing to ask the other app to
  forget it. It is padded to the largest size, so a relay sees one large envelope. It is state, not a message: it is
  never in the list of messages, no timer applies, and kinds 16, 17 and 18 do not accept it inside.
- An older picture that arrives late is ignored, by the clock of its author, as names are.
- Only accepted contacts can give us a picture. One from a stranger, a request or a blocked contact is dropped.
- Our own picture is made by the program that cleans pictures ([ADR-0041](0041-pictures-are-decoded-in-their-own-program.md)):
  upright, a square from the middle, at most 512 pixels and 60,000 bytes. Only its visible pixels are left.
- A picture from a contact is shown without a tap. Before anything decodes it, it must be a JPEG with one simple
  frame, one scan and at most 512 pixels on each side. Then the program that decodes pictures decodes it, as it
  does pictures in chats. Anything else is dropped, and the letter stays.
- Their picture never replaces our name for them or the check, and a ring in the colour of their identity stays
  around it. A locked app shows no pictures ([ADR-0049](0049-locking-closes-the-chats.md)).
- Their picture is stored like a piece of a picture and read when it is shown
  ([ADR-0054](0054-pictures-are-read-when-needed.md)).

## Consequences

- A picture is decoded without a tap. That is a way in for a dangerous picture until the program that decodes is
  locked in on every system (ADR-0055 for Linux). Only accepted contacts can try, and only with the simplest kind
  of JPEG.
- A contact can copy the picture of another contact. Our name for them, the check and the ring stay.
- A relay sees one envelope of the largest size after we give a picture, as after a picture in a chat.
- Taking a picture back cannot erase what an honest or changed app already saved. The app says so.
- Each picture of a contact takes up to 60 kB on the disk, and nothing in memory but when it arrived.

## Alternatives

- **A larger picture in pieces, like pictures in chats.** Rejected: up to 16 envelopes for each change, and pictures
  that arrived only in part.
- **Show a picture only after a tap, or a setting that is off at first.** Rejected by the owner: most people would
  never see pictures. The risk is the same as for pictures in chats today.
- **A profile key, as Signal has.** Not needed: there is no profile server, so the picture rides in the chat.

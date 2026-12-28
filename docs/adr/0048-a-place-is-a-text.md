# 0048. A place is a text, and no map is asked

- **Status:** Accepted
- **Date:** 2026-12-28
- **Enforced by:** `attacks_on_sharing_are_tested`

## Context

People send each other places and contacts. Messengers usually load a map for a place, and the company behind it then
learns where people meet. A contact that is passed on gives someone away who was not asked.

## Decision

- A place is a text message. Its last line is a `geo:` address, as in [RFC 5870](https://www.rfc-editor.org/rfc/rfc5870),
  and the line before it is a name, if there is one.
- The app shows such a message as a card. If the card would leave out anything, the message is shown as a text.
- The person enters the position. The app does not ask the device where it is.
- Nothing is loaded and no other program is started. The position can be copied into any map.
- A position has five decimals, which is about a metre.
- Sharing a contact is an introduction, as in [ADR-0037](0037-introductions-are-no-check.md). Both people are asked first.

## Consequences

- Places are encrypted, disappear, and are forwarded like every text, without a new kind of message.
- An app that knows no places shows a text that people can read.
- Without a map, people have to copy the position from somewhere else. That map then knows it.
- Nothing proves that someone is at a place, or that the name fits.

## Alternatives

- **Load a map.** Rejected, because its owner would learn the place, and when it is looked at.
- **Maps on the device.** Left out for now. They are large, and could be a plugin.
- **A live place.** Rejected for now. It shows where someone goes for hours.
- **Send a contact card.** Rejected, because the contact is not asked.

# 0043. Answers, reactions and changes are notes about one message

- **Status:** Accepted
- **Date:** 2026-12-28
- **Enforced by:** `attacks_with_notes_are_tested`

## Context

People expect to answer one message, to react with a sign, to correct a mistake, and to take a message back. Each of
these changes something that is already in the chat, so each could also be used to change what someone else said.

## Decision

- A note names the message that it is about. It is a normal encrypted event, so relays cannot tell it from a short text.
- Everyone has at most one reaction for each message. It is a sign of at most 32 bytes, without letters, digits or
  spaces, because it stands next to the words of someone else.
- Only the author can change or take back a message. Our app allows changes for 15 minutes.
- A changed message always says so. Pictures and recordings cannot be changed.
- A message that was taken back is erased on both devices, with its pieces, notes and copies in memory. Its place stays,
  and says that something was deleted. Nothing brings it back.
- A message can also be deleted only here. Nobody is told.
- What was not sent yet is not sent any more.
- The app says that the other person may remember or have copied what was taken back.

## Consequences

- The author can change the time that their device tells, so the 15 minutes are a promise of our app and no protection.
- An app that does not follow these rules can keep everything it received.
- Versions of the app from before this decision show answers and reactions as empty messages.
- An answer to a message that is not here any more says so.

## Alternatives

- **Keep earlier versions of a changed text.** Rejected for now, because a corrected mistake would never go away.
- **Delete without a trace.** Rejected, because then a person could be made to doubt what they have read.
- **Any text as a reaction.** Rejected, because it could look like a part of the message.

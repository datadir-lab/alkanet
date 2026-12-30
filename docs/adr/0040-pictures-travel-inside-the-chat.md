# 0040. Pictures travel inside the chat

- **Status:** Accepted
- **Date:** 2026-12-27
- **Enforced by:** `pictures_are_part_of_the_chat`

## Context

Other messengers put an encrypted file on a server, and send a link and a key in the chat. Fetching a link tells the
server who reads when, needs a second kind of encryption, and lets whoever has both open the file for as long as it is
there. Our events can hold 60,000 bytes, and the chat already encrypts, repeats, confirms and saves them.

## Decision

- A picture is cut into at most 16 pieces of 60,000 bytes. Each is a normal event in the chat.
- There is no link, no file at the relay and no extra key. The mode of the chat applies to every piece.
- A picture counts as sent, delivered or failed only as a whole, with one receipt.
- What arrived first stays. A later piece cannot change it, and cannot replace a message.
- Nobody can send a picture before they are accepted.
- `core` does not look into pictures. Apps have to remove hidden data before sending, and treat what they receive as
  dangerous.

## Consequences

- Sending continues after a restart, and one lost piece does not repeat the others.
- Messages written after a picture wait until it is sent.
- A relay sees several large envelopes in a row, and can guess that this is a picture and how large it is.
- 960 kB are enough for a picture that was made smaller, but not for films or other large files. Those need a decision
  of their own.
- Pictures are in memory while the app runs, like all messages. Narrowed by ADR-0054: only what describes them is.

## Alternatives

- **Encrypted files at the relay with a link in the chat.** Rejected for pictures, for the reasons above.
- **Larger envelopes.** Rejected, because every relay would have to accept them, and one lost answer repeats everything.
- **Always 16 pieces.** Rejected for now. It hides the size, but every small picture takes as long as the largest.

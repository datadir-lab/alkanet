# 0047. Forwarding names nobody

- **Status:** Accepted
- **Date:** 2026-12-28
- **Enforced by:** `attacks_on_forwarding_are_tested`

## Context

People pass messages on. If the app says who wrote one, it tells others whom we know. If it says nothing, words of others
look like ours.

## Decision

- A forwarded message says that we did not write it, and not who did. The app points this out before sending.
- It gets a new ID and a new time. What it answered is left out.
- Our own messages are sent like new ones, because we did write them.
- It can go to at most five chats at once. Either all of them get it or none.
- A message of someone else that disappears cannot be forwarded, and nothing that opens once.
- A forwarded text cannot be changed later.
- Messages do not move between the private and the public account.

## Consequences

- The mark is what the sender's app says. It proves nothing, and a changed app can leave it out.
- Someone who gets the same picture from two people can see that it is the same.
- People can still copy a text by hand.

## Alternatives

- **Name the author.** Rejected, because it tells others whom we know.
- **Ask the author first.** Rejected for now. It would say to the author what we do with their message.
- **Count how often something was forwarded.** Rejected, because the number says how it spread.

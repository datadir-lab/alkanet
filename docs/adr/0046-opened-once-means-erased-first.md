# 0046. What opens once is erased before it is shown

- **Status:** Accepted
- **Date:** 2026-12-28
- **Enforced by:** `attacks_on_opening_once_are_tested`

## Context

Some pictures and recordings should not stay in a chat. If an app deletes them after they were shown, stopping the app
at the right moment gives a second chance.

## Decision

- The author chooses for each picture or recording whether it opens once.
- Opening it erases it from the disk first. Then it is shown from memory, until the person leaves its page.
- The author keeps no copy, and sees only that they sent one.
- The author is not told when it was opened. That it arrived is said as for all messages.
- If the app cannot show pictures at all, it says so and erases nothing.
- Before sending, the app says that someone can still photograph the screen or use an app that keeps everything.

## Consequences

- A picture that is damaged is gone after trying to open it.
- If the computer stops while it is shown, it is gone too.
- If nobody opens it, it stays until the time of the chat is over, or for ever if the chat has none.
- What was shown can stay in the memory of the graphics card or in a swap file for a while.
- The app does not prevent pictures of the screen, because it could not on all systems.

## Alternatives

- **Erase when the page is left.** Rejected, because stopping the app would keep it.
- **Tell the author.** Rejected, because it says when someone looked at their phone.
- **Let the author open it again.** Rejected, because the picture would stay on their device.

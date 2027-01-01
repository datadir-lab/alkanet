# 0065. The window stays out of screenshots

- **Status:** Accepted
- **Date:** 2026-12-31
- **Enforced by:** `the_window_is_kept_out_of_screenshots`

## Context

Screenshots, screen recordings and screen sharing copy whatever the window shows, and Windows Recall does it by
itself. [ADR-0049](0049-locking-closes-the-chats.md) said that stopping screenshots was not possible on computers with
our toolkit yet. Rune can now ask the system to leave a window out: `SetWindowDisplayAffinity` on Windows 10 2004 and
later, `NSWindow.sharingType` on macOS. It is best effort, not a security boundary. Linux has no such request, and
macOS 15 lets ScreenCaptureKit record such windows anyway.

Hiding the window also hides it from magnifiers, screen readers that read the screen, and remote help, and people
cannot send a screenshot with a bug report.

## Decision

This narrows ADR-0049. Its alternative "Stop screenshots" is now taken, on Windows and macOS.

- The window asks to be left out of screenshots and screen sharing before its first picture.
- The page about this device has a switch that allows them again, at once. The choice is saved with the other
  choices of ADR-0049, as a new bit that means "allowed", so choices saved before keep the window out.
- While the app is locked, the choice is not known, and the window is left out.
- On systems that cannot do it, there is no switch. The page says that the system does not allow it.
- The text says plainly that a camera or another program can still see the screen.
- The app calls only Rune, without `unsafe` code.

## Consequences

- Magnifiers, screen readers that read the screen, and remote help see a black window until the person allows
  screenshots.
- A camera, a program with the rights of the person, macOS 15 or later, and Linux still see everything (T156).

## Alternatives

- **Always hidden, without a switch.** Rejected, because people who need a magnifier or remote help would have no way out.
- **Visible at first, with a switch to hide it.** Rejected, because most people would stay unprotected, also from Recall.

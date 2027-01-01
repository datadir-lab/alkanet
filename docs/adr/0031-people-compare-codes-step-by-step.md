# 0031. People compare codes step by step, and nothing can be confirmed without one

- **Status:** Accepted
- **Date:** 2026-12-27
- **Enforced by:** `attacks_on_checking_someone_are_tested`

## Context

Both people saw the same 60 digits, and the app did not remember whether they compared them. Studies show that
people press "verified" without comparing, and that some compare codes in the very chat that is attacked. A guided
comparison worked for 90% of people. The research is in [docs/research/13](../research/13-first-contact.md).

## Decision

- Every account has a code with 30 digits. It is the half that belongs to one side in what Signal calls a safety
  number, made by the same library.
- Each person enters the code that the other one sees. The app never shows the code that it expects, so there is
  nothing to confirm without asking.
- Before that, people say how they talk: together or in a call. A chat is not offered.
- A code whose groups are all written in any of our chats is refused.
- A comparison in a call is shown as a part of a check, because voices and faces can be imitated. It never replaces
  one in person.
- The app remembers when and how a check was done, and says in every other chat that nobody checked it.
- Different codes lead to a warning that says what to do.
- Together, the app also shows the code as a QR code, and scanning it with a camera counts as a check in person.
  The picture holds only `ALKANET-CHECK-1:` and the 30 digits, never a name, an account key, a relay or a device
  (`docs/protocol/scan-code.md`). A scan without that marker, or with another version, is no code: it is refused
  and never shown as different. In a call no QR code is shown, because a picture on a video call is as easy to
  copy as the digits.

## Consequences

- Entering 30 digits is slower than looking at them. That is the point.
- Both people have to do it. One of them alone only knows about the other side.
- People can still lie to the app about how they talk, or enter a code from a picture or another messenger.
- A code is the same for all contacts, so two contacts can match it. They can already do that with the account.
- Scanning a code needs a camera, so it comes with the Android app. The desktop app only shows the code.
- A screenshot of the QR code links the account just as one of the digits does.

## Alternatives

- **A switch for "checked".** Rejected, because most people press it without comparing.
- **Words instead of digits.** Rejected for now, because they need a list for each language, and digits work in all.
- **Fewer digits.** Rejected, because someone could then look for an account with the same ones.

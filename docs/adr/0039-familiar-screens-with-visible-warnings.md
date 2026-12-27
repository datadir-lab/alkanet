# 0039. Screens are familiar, and warnings stay visible

- **Status:** Accepted
- **Date:** 2026-12-27
- **Enforced by:** `easy_screens_keep_their_warnings`

## Context

People know how a messenger works. Ours looked different: up to five lines of explanation stood above each chat, and
three buttons with unfamiliar names. When everything is explained all the time, people stop reading, also what matters.

## Decision

- The app has a list of chats and one open chat. The list shows the last message, how long ago it was, and how many are
  new. Requests are first.
- One button starts a chat. It leads to two choices: invite someone, or use an invite.
- Below the name in a chat is one line that says whether we checked who it is, and how messages travel. Pressing it
  opens everything about this contact.
- What a person has to know or do now stays above the messages: the contact is blocked, messages wait, a name can be
  mistaken for another, or a contact suggests to meet someone.
- Explanations are where the choice is made. Before something with less protection, or something final, there is still a
  question.
- A message is read when its chat is open and the window has the focus. Only this device knows. There is no setting to
  tell others, because we do not send it at all.
- Times are given as how long ago, because the time zone would need another outside crate.

## Consequences

- People who never press the name do not see the whole explanation of the connection, only the few words in the line.
- Nobody outside the project has tried these screens yet.
- Pictures of people are the first letter of their name. The colour depends on their key, but there are only a few, so
  it proves nothing.

## Alternatives

- **Keep all explanations in the chat.** Rejected, because warnings disappear among them.
- **A sign for checked contacts instead of words.** Rejected, because people take a sign for a promise of more than was
  checked.
- **Tell others that we read their message.** Rejected, because it shows when somebody is at the device.

# First contact and what others learn about us

- **Status:** Steps 1 and 2 are built. Steps 3 and 4 are planned
- **Decision:** [ADR-0030](../adr/0030-people-agree-before-they-are-contacts.md)
- **Research:** [First contact, impersonation and what others learn about us](../research/13-first-contact.md)
- **Attacks and tests:** [docs/threats](../threats/README.md), T82 to T105

## Goals

- Nobody becomes a contact, gets an answer or learns our name without a choice by us.
- It is hard to mistake one person for another, and the app never claims more than was checked.
- Every known attack has a test, an issue, or a plain statement that it is not solved.

## Step 1: agree first

1. Ana makes an invite for "Ben". The name stays on her device. The invite works once and ends after 14 days.
2. Ben pastes it, chooses what he calls her, and sees what he sends: a name that he can remove, the address of his
   relay and a code for his account.
3. Ana is asked "Was it Ben?". She asks him in person or another way, and accepts or declines.
4. Until then nothing is sent to him, and what he writes waits at the relay.

A request carries no text of its own. A text would reach us before we agree, and could insult or deceive.

## Step 2: guided check

People enter the code that the other one sees, instead of pressing a switch. The app records how and when. Codes sent
in a chat and introductions do not count, and a call counts less. See
[ADR-0031](../adr/0031-people-compare-codes-step-by-step.md).

## Step 3: name and picture

We choose who gets them, and see who has them. Pictures lose their hidden data first. See
[#125](https://github.com/datadir-lab/alkanet/issues/125).

## Step 4: spaces, introductions and public addresses

- A separate account for each space, approval of new members, and a limited member list:
  [#37](https://github.com/datadir-lab/alkanet/issues/37)
- Introductions that say who made them: [#126](https://github.com/datadir-lab/alkanet/issues/126)
- An optional public address, off by default and replaceable
  ([ADR-0038](../adr/0038-public-addresses-show-weekly-keys.md)):
  [#128](https://github.com/datadir-lab/alkanet/issues/128)

## Open questions

- Do people without technical knowledge understand "Was it Ben?"? Nobody has tried it yet.
- Is 14 days right? No study was found.

# One account on several devices

- **Status:** Accepted design. Steps 1 and 2 of section 11 are built
- **Date:** 2026-12-26
- **Decision:** [ADR-0022](../adr/0022-one-account-separate-devices.md); attacks are in [docs/threats](../threats/README.md)
- **Issue:** [#18](https://github.com/datadir-lab/alkanet/issues/18)

This replaces the lines about device keys in
[section 4 of the architecture design](2026-12-25-architecture-design.md#4-encryption-and-identity).

## 1. Goals

- Contacts see one person and compare one safety number, however many devices there are.
- No device depends on another one being online to send or receive.
- A lost or stolen device can be removed, and its owner stays in control.
- No server knows accounts or devices.

**Not goals:** copying saved chats between devices as files, hiding the number of devices from contacts,
devices shared by several people.

## 2. Keys

```text
recovery key        names the main device, or the next recovery key
  main device       signs the device list
    device          own keys, sessions and mailboxes; signs that it joined
```

| Key | Where it is | If it is stolen |
|---|---|---|
| Recovery key | On paper. Until it is written down, on the first device | The thief can take over the account |
| Main device | One device | The thief can read, write, and change the list until the recovery key replaces it |
| Other device | That device | The thief can read and write until the main device removes it |

- The recovery key is made during setup. The app shows it as a phrase of 12 words, asks for some of them, and
  then deletes it.
- Writing it down can be skipped. It then stays on the first device, sealed separately, and showing it needs
  the passphrase again. The app keeps a visible reminder.
- Until the check, the device keeps the 16 bytes of the phrase, not the key, so that the words can be shown
  again. After the check, no device holds the recovery key: a new term needs the words typed.
- Accounts from before phrases have a random first recovery key, which no words can show. At the first start
  of a version with phrases, the main device makes a phrase and signs term 2 with the old key: the phrase key
  as recovery key, the same main key. It signs the list again for term 2, saves both with the phrase in one
  change, and only then forgets the old key. The account, and so the safety code, stay the same. Contacts
  see the usual line that the phrase was replaced. Other devices of the account do nothing.
- The first recovery key stands for the account forever. It can name a next one, for example when the phrase
  leaked, and is worthless afterwards. This needs the old phrase, not only an unlocked device.
- Signatures of the recovery key and the main device use a classical and a post-quantum algorithm, and both
  must be valid ([ADR-0024](../adr/0024-two-signatures-for-accounts.md)).

## 3. Device list

- The recovery key signs: account, term, main device, next recovery key if there is one. The term rises with
  each of these statements, and each one must be signed by the recovery key that was valid before it.
- The main device signs: account, term, number, date and all devices. The number rises with every change.
- Every listed device signs that it belongs to the account. Nobody can list someone else's device as theirs.
- At most 5 devices. Contacts do not see names such as "laptop", only a number for each device.

Rules for whoever receives a list:

| Received | Result |
|---|---|
| A higher term, or the same term and a higher number | It replaces the old one |
| An older one | Ignored |
| The same term and number with other devices | Blocking warning: the main device was copied or stolen |
| Two different statements of the recovery key for one term | Blocking warning: the phrase is in two hands |
| An invalid signature | Counted and ignored |

Every message names the term and number that its author knows for both accounts. Whoever is behind asks for the
new list. The main device signs again every week. After 35 days without a new list, contacts write only to the
main device, and see why. Otherwise a relay could hide a removal by dropping messages.

## 4. Adding a device

1. On the main device, choose "Add a device" and enter the passphrase. It shows a code that works once, for
   five minutes.
2. On the new device, choose "I already use Alkanet" and scan or paste the code. It shows the name of the
   account it would join.
3. Both devices show the same six digits. The person compares them, and confirms on the main device.
4. The person chooses what to copy: nothing, the messages of the last 30 days, or all of them. Nothing is
   chosen in advance.
5. The new device makes an invite for each contact. The main device sends these with the new list.
6. Each contact's app uses its invite by itself. Until then, that chat says that it is being connected.

Only a device without an account can join one. Scanning a stranger's code therefore never adds their device to
your account. At worst, an empty device joins theirs, which is why it shows the name first.

The device with the account has no place to enter a code. Attacks in which a website shows a code to type in
therefore find nothing to work with.

Attackers may still ask someone to send them the code and to confirm. The question therefore says: "This device
will read all your new messages. Alkanet never asks you to do this." Afterwards every device and every chat shows
a notice about the new device, until it is confirmed on each of the owner's devices. It offers to remove it.

An attacker who sees the code must not be able to choose keys that give the same six digits. This needs an
established method where both sides commit to their keys first, not one of our own.

## 5. Messages

- The author's device encrypts an event for each device of the reader and for each of their own other devices.
  All copies have the same event ID, so it is shown once.
- For two people with two devices each, one message is encrypted three times instead of once.
- "Delivered" means that at least one device of the reader has it.
- Each copy waits by itself, with its original protection. A device that is away delays nobody.
- Own devices also tell each other: read up to here, contact added, chat deleted, mode changed. If two modes
  conflict, the stricter one applies.
- "Contact added" carries the contact's whole account, which grows with its devices and changes. When it does not
  fit one event, it travels in parts, as a large account does (kind 28 in `docs/protocol/message-format.md`). Only
  our own listed devices may send it, whole or in parts. When a device is added, a relay sees several large
  envelopes between our own devices, one set per contact with a large account. Padding to 65,536 bytes hides
  their exact size.
- Every pair of devices uses its own mailboxes. No mailbox is shared, so removing a device changes no other.

## 6. Removing a device

- The main device signs a list without it. Contacts delete their sessions with it and stop writing to it.
- Until a contact receives the new list, that contact still writes to the removed device. The app shows how many
  contacts have the new list.
- What the device already has stays readable for whoever can unlock it. The app says so.
- Moving the main role needs the recovery key, which signs a new term. The app asks for the phrase if it was
  written down. Contacts are told, and the safety number stays the same.

## 7. Recovery

| Lost | Without phrase | With phrase |
|---|---|---|
| Another device | Remove it on the main device | The same |
| The main device | Others keep chatting until the list expires, and nobody can add or remove devices | Another device becomes the main one |
| A stolen, unlocked main device | Give up the account, and tell contacts in another way | The thief is removed |
| All devices | Everything is lost | The account comes back, but **neither chats nor contacts** |

A leaked phrase is replaced with the old one, and contacts who know that never follow the old one again. If the attacker was
faster, contacts are told that the main device changed, and verified contacts have to confirm before they write
again. If both use the phrase, chats are blocked until people talk to each other in another way.

The last case needs more than a phrase: contacts are known only to the devices. A small encrypted backup can hold
the contact list and one unused invite for each contact. It never contains running sessions, because restoring
those would use keys twice. It is a later step, and until then the app must not call the phrase a backup.

## 8. What others can learn

| Who | Learns |
|---|---|
| Contacts | How many devices there are, which one wrote, and when one is added or removed |
| Relays | That several mailboxes receive something at the same moment. Different relays and Tor make this harder to connect |
| Others | Nothing. No directory exists |

## 9. Existing chats

Saved chats of the prototype are kept. The device becomes the main device of a new account, and tells its contacts
inside the existing chats. Safety numbers change once, and have to be compared again.

## 10. Tests that have to exist

- Every device of both people shows the same messages once, on a poor network, with crashes and with devices that
  are away for days.
- A removed device receives nothing from contacts who have the new list, also if it signs lists with old dates.
- Two different lists with the same number block the chat.
- An expired list limits writing to the main device.
- A device that nobody confirmed, and a code that was used or is too old, get nothing.
- An attacker who sees the code cannot make both devices show the same digits.
- The phrase replaces a stolen main device, whatever that one signed.
- A replaced phrase opens nothing for contacts who know the new one.
- Every attack in [docs/threats](../threats/README.md) that is planned here

## 11. Order

1. Accounts and device lists in `src/identity/core`, with vectors and hostile input
2. Contacts are accounts with exactly one device. This changes invites, storage and safety numbers, and is the
   part that gets more expensive with every other feature
3. Tor ([#23](https://github.com/datadir-lab/alkanet/issues/23))
4. Several devices in the simulation, then linking in the command-line client
   ([#103](https://github.com/datadir-lab/alkanet/issues/103))
5. Recovery phrase, and moving the main role ([#104](https://github.com/datadir-lab/alkanet/issues/104))
6. Screens in the desktop app, and copying history
7. Backup of contacts ([#105](https://github.com/datadir-lab/alkanet/issues/105))

Nobody can add a second device before step 4, and no release offers it before step 5.

## 12. Open questions

- The form of the phrase, and the method behind the six digits. Both need outside
  review ([#52](https://github.com/datadir-lab/alkanet/issues/52)).
- Whether losing the main device without a phrase should end the account after 35 days, or whether contacts may
  choose to keep writing to the other devices.
- How a copied device is noticed ([#106](https://github.com/datadir-lab/alkanet/issues/106)).
- Radio: whether a message goes to all devices or only to one that the reader chose.
- Groups: whether a member is an account or a device ([#17](https://github.com/datadir-lab/alkanet/issues/17)).
- Whether 5 devices, one week and five minutes are right. They are first guesses. The 35 days are WhatsApp's.

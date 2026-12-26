# One account on several devices

Date: 2026-12-26. Sources marked (S) were read only as a search excerpt or abstract.

## Findings

| Finding | Source |
|---|---|
| Signal's linked devices share the identity key, but have separate session keys. History can be copied once, when linking | [1] |
| In Sesame, the sender encrypts once for each device of the reader, and once for each of their own other devices | [2] |
| Restoring an old copy of a device leaves sessions that no longer match | [2] |
| Attackers could register a device of their own on a Signal account. The authors propose to make this visible, and a stronger registration (S) | [3] |
| Attackers disguise Signal's linking codes as group invites or security alerts. Whoever scans one adds the attacker's device | [4] |
| WhatsApp gives each device its own key. The main device signs a numbered device list, and the new device signs too, so neither can adopt the other by force | [5] |
| WhatsApp's lists expire after 35 days, so that a server cannot hide a removal forever | [5] |
| Removing a compromised device lets a WhatsApp user recover security | [5] |
| WhatsApp shows the devices of any user to anyone, even without a message. Limiting this to contacts is a large improvement, and hiding it completely needs another protocol | [6] |
| Session gave all devices one key and is replacing that. Its new version compares emoji when linking, and changes the account keys when a device is removed. Device groups were still in progress in October 2026 | [7] |
| SimpleX does not support one profile on several devices, because it found no option that is secure enough (S) | [8] |

## What follows for us

These are our conclusions, not statements from the sources.

- **Own keys for each device.** A shared key cannot be taken back from a stolen device.
- **One main device.** If every device may remove others, a stolen one can remove the owner's. It can also
  sign with an old date after it was removed, and people who were offline cannot tell who was first.
- **The current device shows the code.** This is the opposite direction to Signal. Scanning a stranger's code
  then cannot add their device to your account.
- **Only contacts learn about devices.** We have no directory that anyone could ask.
- **Lists expire**, because relays can drop messages.

## Sources

1. <https://signal.org/blog/a-synchronized-start-for-linked-devices/>
2. <https://signal.org/docs/specifications/sesame/>
3. <https://eprint.iacr.org/2021/626>
4. <https://cloud.google.com/blog/topics/threat-intelligence/russia-targeting-signal-messenger>
5. <https://kclpure.kcl.ac.uk/ws/files/324396471/whatsapp.pdf>
6. <https://usenix.org/system/files/woot24-beery.pdf>
7. <https://getsession.org/blog/session-protocol-v2-update>
8. <https://x.com/SimpleXChat/status/1837436923360825812>

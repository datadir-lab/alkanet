# How attackers take over messenger accounts

Date: 2026-12-26. Sources marked (S) were read only as a search excerpt. We describe attacks only as far as it
helps to defend against them.

## What happens in practice

Encryption was not broken in any of these cases. Attackers used the people, the device, or a feature.

| Attack | How it works | Source |
|---|---|---|
| Linking by false code | A page looks like a group invite or security alert. Its QR code links the attacker's device to the victim's account. The most used method against Signal | [1] |
| Linking by typed code | "I found your photo": a page asks for the phone number, starts linking, and shows the real code. The victim types it into WhatsApp and approves the attacker. Many never notice the new device | [2] |
| False support | A message from "Signal Support" asks for codes and PINs. Thousands of accounts were affected (S) | [3] |
| Stealing the recovery key | Since June 2026 the same groups ask for Signal's backup key, which opens old messages. Making a new key makes the stolen one useless (S) | [3] |
| Copying the desktop app | Malware copies the folder of a logged-in Telegram, and continues the session elsewhere. A second factor does not help, and nobody is told (S) | [4] |
| Reading the desktop database | A script decrypts the database of Signal Desktop and uploads new messages again and again | [1], [5] |
| Short access by an insider | Someone who uses a computer for a moment can clone the desktop apps of Signal, WhatsApp and Telegram (S) | [6] |
| Captured devices | Soldiers' phones were linked to the attacker's account right after capture | [1] |
| Forensic tools | They work much better on a device that was unlocked since it was started. Messages were also found in the system's notification storage (S) | [7] |
| Photos of recovery phrases | Apps, also from official stores, search photos for wallet phrases with text recognition. Others watch the clipboard (S) | [8] |
| Someone close | Partners often own the device or know its passwords. Monitoring is part of many abusive relationships (S) | [9] |

We found no measurements of how well people compare codes, and nothing reliable about forced unlocking.

## What follows for us

- **Nothing to type in.** An app that has an account offers no place to enter a linking code. The typed code
  attack then needs a victim who sends out a code of their own, although the app says not to.
- **Loud and lasting.** A new device is announced on all devices and in every chat, until someone confirms it.
- **The phrase can be replaced.** A leaked one must not be a danger forever.
- **No key next to the data.** The passphrase is never saved, so a copied folder alone is not enough.
- **Copies have to be noticed.** A passphrase does not stop malware on a computer that is in use.
- **No support contact in the app**, so that nobody can pretend to be it.
- **Notifications contain no text** unless someone chooses that.
- **Paper, not pictures.** The app blocks screenshots of the phrase where the system allows it, and has no
  button to copy it.

## Sources

1. <https://cloud.google.com/blog/topics/threat-intelligence/russia-targeting-signal-messenger>
2. <https://www.gendigital.com/blog/insights/research/ghostpairing-whatsapp-attack>
3. <https://www.bleepingcomputer.com/news/security/fbi-russian-hackers-now-target-signal-backup-recovery-keys/>
4. <https://flare.io/learn/resources/blog/telegram-session-stealerpastebin-hosted-powershell-script-targets-desktop-web-sessions>
5. <https://cloud.google.com/blog/topics/threat-intelligence/threats-to-defense-industrial-base>
6. <https://arxiv.org/pdf/2301.05653>
7. <https://discuss.grapheneos.org/d/13107-grapheneos-and-forensic-extraction-of-data>
8. <https://www.theblock.co/news/defi/2026-07-27-sparkkitty-malware-hidden-in-mobile-apps-scans-photos-for-crypto-wallet-seed-phrases-409716>
9. <https://nixdell.com/papers/stalkers-paradise-intimate.pdf>

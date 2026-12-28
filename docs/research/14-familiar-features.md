# 14. What people know from WhatsApp

Status: research input. Researched 2026-12-28. Question: what does someone miss who comes from WhatsApp, and which parts
would cost protection?

**How to read this.** What WhatsApp does was read in excerpts of its own help pages and blog, unless marked. **[Secondary]**
comes from reporting about it. **[Inference]** is our own reasoning. We did not test WhatsApp itself.

## Key findings

1. **Calls and sharing media are used by most people.** In a survey by Bitkom, half of the people used WhatsApp for calls
   and 70% shared media **[Secondary]** ([Notta](https://www.notta.ai/en/blog/whatsapp-statistics)). WhatsApp counted 7
   billion voice messages a day in 2022 ([TechCrunch](https://techcrunch.com/2022/03/30/people-are-sending-7-billion-voice-messages-on-whatsapp-every-day)).
2. **Compressed speech can leak through encryption.** With a changing bitrate, the sizes of packets follow the sounds. A
   study of 2008 found known phrases in encrypted calls with 50% accuracy on average, and over 90% for some
   ([paper](https://www.cs.unc.edu/%7Efabian/papers/oakland08.pdf)). A constant bitrate stops this
   ([paper](https://par.nsf.gov/servlets/purl/10178638)). Voice messages arrive as a whole, so less leaks than in a call,
   but the total size would still depend on what was said **[Inference]**.
3. **Some familiar features exist to be watched.** When someone was last there, that they are typing, and automatic
   previews of links all tell others something nobody decided to say **[Inference]**.

## Comparison

| Feature | WhatsApp | Alkanet | Plan |
|---|---|---|---|
| Text, receipts | Yes | Yes. Receipts come late on purpose | Done |
| Pictures | Yes | Yes. Hidden data is removed, and we see it before sending | #33 |
| Documents and films | [Up to 2 GB](https://faq.whatsapp.com/453914586839706/) | No | #33 |
| Voice messages | [Listen before sending](https://faq.whatsapp.com/1044960269529733/), [1.5 and 2 times faster](https://blog.whatsapp.com/making-voice-messages-better) | Yes | Done |
| Replies, reactions | [One reaction for each message](https://faq.whatsapp.com/424198503229937/) | Yes | Done |
| Change a message | [15 minutes](https://techcrunch.com/2023/05/22/whatsapp-now-lets-you-edit-messages-with-a-15-minute-time-limit) | Yes | Done |
| Delete for everyone | [Yes](https://faq.whatsapp.com/1370476507114859/), about two days **[Secondary]** | Yes | Done |
| Forward | [At most five chats, fewer if forwarded often](https://faq.whatsapp.com/438030990196032/) | Yes | Done |
| Search, star, pin, mute, archive | [Yes](https://faq.whatsapp.com/702087643854252/) | Yes | Done |
| Disappearing messages | [1, 7 or 90 days](https://faq.whatsapp.com/3307102709559968) | Yes | Done |
| Lock the app or a chat | Yes | The app, by hand or after a pause. A single chat not yet | Done |
| Open once | [Pictures, films and recordings](https://faq.whatsapp.com/1077018839582332) | Yes | Done |
| Place, contact | [Also a live place](https://faq.whatsapp.com/453914586839706/) | Yes, without a map. Contacts are introduced, and both agree | Done |
| Groups | Up to 1,024 people **[Secondary]** | No | #35, #36 |
| Communities, channels | Yes | No | #37 |
| Polls, events | Yes | No | #160 |
| Calls | [Up to 32 people, sharing the screen](https://faq.whatsapp.com/1148204430154253) | No | #157 |
| Status | Yes | No | #159 |
| Profile picture | Yes | Only a name | #125 |
| Stickers | Yes | No | #43 |
| Notifications | Yes | No | #92 |
| Several devices, backup | Yes | No | #103, #105 |
| Block | [Yes](https://faq.whatsapp.com/1142481766359885/) | Deleting a contact. Strangers get no answer | Done |

## What we leave out

- **Finding people by phone number.** It needs a list of everyone's numbers.
- **Last seen, and typing.** At most if both choose it.
- **Previews of links without a question.** Loading a page tells its owner who reads when, and from where.
- **Reports with messages to a company.** Nobody could receive them. In groups, owners decide.
- **An assistant that reads along, payments and advertising.**

## Order

Each step is useful alone, and later ones build on it **[Inference]**.

1. Voice messages, because pictures already solved how large things travel.
2. Replies, reactions, changing and taking back. They are small, and groups need them.
3. Search, pin, mute and archive. Nothing of it leaves the device.
4. Groups, then polls and events.
5. Disappearing messages, opening once, forwarding, places.
6. Documents and films, which need a decision about large files.
7. Calls and updates. Calls need a decision about routes: through Tor they are slow, and directly they show IP addresses.

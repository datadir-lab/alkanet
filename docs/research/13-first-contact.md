# First contact, impersonation and what others learn about us

Date: 2026-12-27. Marks: (F) read in full, (P) relevant parts read, (S) only a search excerpt. We describe attacks
only as far as it helps to defend against them. Reddit could not be read. Onion sites were not visited: what
we say about their users comes from studies and reports on the normal web.

Every finding names the row in [docs/threats](../threats/README.md) with its test or its issue.

## Attacks in practice

| Finding | Source | Row |
|---|---|---|
| Whoever sees an invite can pose as the person it was for (F) | [1] | T82 |
| Expired invites to groups were registered again and led to attackers (P) | [2] | T83 |
| Messengers answered strangers with receipts, which showed devices, screen use and rough location (P) | [3] | T84, T100 |
| Someone becomes a contact, and then takes the name of a friend (F) | [4] | T86 |
| 349,411 accounts on four platforms had names made to look like brands (P) | [5] | T86 |
| Journalists accepted "support" accounts (F). Officials warn of thousands of cases (F) | [6], [7] | T87 |
| Invites with hateful names and pictures reached people before they accepted (P) | [8] | T89 |
| A server could put messages into Signal chats of others, until it was fixed (P) | [9] | T93 |
| Delta Chat had five attacks that audits had missed, one of them a wrongly assigned contact (P) | [10] | T93 |
| 3.5 billion WhatsApp accounts could be listed, 57% with a public picture (P) | [11] | T96 |
| Whoever introduces two people can stay between them (F) | [12] | T98 |
| 12 of 20 people pressed "verified" without comparing. A guided way worked for 90% (P) | [13] | T99 |
| 7 of 18 people sent files to an impostor. Four of them had compared codes in the attacked chat (P) | [14] | T99 |
| People recognised only 73% of imitated voices (S) | [15] | T99 |
| Previews of links showed the reader's IP address to the author (P) | [16] | T92 |
| The public address of a newspaper belonged to an impostor for a while (F) | [17] | T102 |
| Agents joined groups under false names, and took over trusted accounts (S, F) | [18], [19] | T103 |
| Times of activity linked two names of one person (P) | [20] | T100, T68 |
| Police made people reveal contacts and lure friends (P) | [21] | T105 |
| Codes for linking a device were given out as invites to groups (P) | [22] | T20 |

## What people ask for

About 60 discussions, mostly by technical people who write English, so they show that a wish exists and not how
common it is.

- No phone number, private names for others, and separate identities for separate groups
- Pictures only for chosen people, and a way to see who has them
- One address for posters, tips and helplines, which invites for one person cannot replace
- Clear states when an invite waits, was used or has ended
- People gave up on private messengers mostly because friends were missing, batteries drained and notifications
  did not arrive. Better invites do not change that

## What was not found

- Any study of invites that work once, requests and private names together
- Any measurement of how many days an invite should last. 14 days is our judgement, and also how long relays
  keep messages. Briar uses 48 hours and SimpleX about three weeks
- Any other messenger that asks before accepting someone with an invite that works once

A test with a few people who do not know the app would tell us more than further reading.

## Sources

1. <https://raw.githubusercontent.com/simplex-chat/simplexmq/stable/protocol/security.md>
2. <https://research.checkpoint.com/2025/from-trust-to-threat-hijacked-discord-invites-used-for-multi-stage-malware-delivery/>
3. <https://arxiv.org/pdf/2411.11194v4>
4. <https://docs.cwtch.im/security/risk>
5. <https://www.usenix.org/system/files/usenixsecurity24-acharya.pdf>
6. <https://netzpolitik.org/2026/phishing-attack-numerous-journalists-targeted-in-attack-via-signal-messenger/>
7. <https://www.uni-marburg.de/de/universitaet/administration/verwaltung/stabsstellen/sis/aktuelles/nachrichten/202602_bfv_bsi_gemeinsame-sicherheitshinweis.pdf>
8. <https://github.com/element-hq/element-meta/issues/2486>
9. <https://www.usenix.org/system/files/usenixsecurity26-truong.pdf>
10. <https://www.usenix.org/system/files/usenixsecurity24-song-yuanming.pdf>
11. <https://arxiv.org/pdf/2511.20252>
12. <https://code.briarproject.org/briar/briar-spec/-/raw/master/clients/Introduction-Client.md>
13. <https://www.usenix.org/system/files/conference/soups2018/soups2018-vaziripour.pdf>
14. <https://www.usenix.org/system/files/soups2024-haring.pdf>
15. <https://discovery.ucl.ac.uk/id/eprint/10174794/1/journal.pone.0285333.pdf>
16. <https://mysk.blog/2020/10/25/link-previews/>
17. <https://freedom.press/digisec/blog/lessons-from-the-intercepts-signal-tipline-username-breach/>
18. <https://minnesotareformer.com/2026/10/12/how-homeland-security-infiltrated-anti-ice-organizations-during-operation-metro-surge/>
19. <https://www.nbcnews.com/tech/tech-news/federal-agent-says-he-secretly-infiltrated-silk-road-n286476>
20. <https://www.theregister.com/2019/01/29/how_i_caught_silk_road_mastermind/>
21. <https://www.hrw.org/report/2023/02/21/all-terror-because-photo/digital-targeting-and-its-offline-consequences-lgbt>
22. <https://cloud.google.com/blog/topics/threat-intelligence/russia-targeting-signal-messenger>

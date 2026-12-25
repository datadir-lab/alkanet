# Community preferences, legal climate and trust

Research date: 25 December 2026. Scope: what privacy, activist, self-hosting and open-source communities want from messengers, and the legal and governance risks of building one. This is information, not legal advice. Take counsel in the founding entity's jurisdiction before launch.

## How to read this document

Evidence labels used on claims:

| Label | Meaning |
|---|---|
| **[P]** | Primary source (law, regulator, court or project statement, peer-reviewed study) that was opened and read |
| **[S]** | Secondary source (press, law firm, NGO) that was opened and read |
| **[Snip]** | Seen only through a search-result summary. The page was not opened, or it blocked access. Verify before relying on it |
| **[F]** | Forum or blog opinion, dated. Anecdote, not data |
| **[Inf]** | My inference |

**Sampling bias.** Forum evidence comes mainly from Hacker News (HN) and the Privacy Guides forum, with a little Lemmy and Lobsters. Reddit blocked automated access, and Mastodon was seen only in snippets. These groups are English-speaking, technical, mostly not at risk, and vocal when annoyed. Only top-level HN comments were sampled (12 to 14 per thread), so nothing here measures how common a view is. The academic studies cover people the forums do not, but most are small (n = 11 to 60). Where forums and studies conflict, this document weights the studies.

---

## Key findings

**Community**

1. **Reliability and reachable contacts beat every other feature.** A 60-person interview study found fragmented user bases and lack of interoperability were the main obstacles to secure messaging, not usability. The [developer of a leading XMPP client](https://gultsch.de/posts/how-do-we-gain-traction/) argued much the same in September 2026: people care about "reliable message delivery and the ability to reach their friends" **[F]**. (High confidence)
2. **People leave decentralized messengers because of broken decryption, device verification, slowness and uneven clients.** Ideology is rarely the reason. Matrix is the best-documented case. (High confidence that these are the dominant complaints; no quantitative churn data exists)
3. **At-risk users and enthusiasts ask for different things.** At-risk users ask for no phone numbers, remote deletion, admin control, app disguise, PIN locks and large pseudonymous groups. Enthusiasts ask for federation, self-hosting, metadata protection and licence purity. (High confidence)
4. **The 2026 evidence against activists came from devices and group members, not broken encryption.** Examples are notification databases, undeleted local data, seized phones and infiltrated groups. Endpoint hygiene matters at least as much as transport anonymity. (High confidence)
5. **The phone-number gap is closing.** Signal put number-free registration into its Android beta in September 2026 for a $2.99 fee. "No phone number" is now a baseline, not a differentiator. (High confidence on the beta; stable-release status unverified)
6. **Funding failure is the most common way these projects die.** Session let all its employees go in 2026. Briar went into maintenance mode without funding. The Matrix.org Foundation still ran a loss of 34% of costs. (High confidence)
7. **"Please, no more messengers" is a real position.** The direct test, a July 2026 Privacy Guides thread asking whether there is room for another one, drew mostly negative replies. A new project needs a gap that nobody else fills. (Medium confidence; one small thread)

**Legal**

8. **End-to-end encryption is legal in the EU, and the 2026 interim law excludes it from scanning.** The permanent CSA Regulation has no agreement: the seventh trilogue failed on 8 December 2026. The file is alive, and targeted detection orders were still on the table. (High confidence)
9. **What puts developers in prison is a money function plus promotion to criminals.** Samourai involved fees, transaction coordination and documented marketing on a darknet forum. Tornado Cash is still undecided: **an oral ruling on Roman Storm's acquittal motion is set for 8 January 2027**. (High confidence)
10. **Under the EU Cyber Resilience Act, the funding model decides the legal role.** Final guidance (17 November 2026) puts individuals publishing unmonetised software out of scope, gives non-profits light steward duties without fines, and treats paid servers sold through a free app as commercial activity. (High confidence)
11. **UK law is the most awkward for a multi-operator network.** Its exemptions cover email, SMS/MMS and one-to-one live voice, but not general text messaging. How it applies to relays is unresolved. (High confidence on the text; low on enforcement)
12. **Distribution is now a censorship point.** In July 2026 India ordered GitHub to remove Bitchat within three hours, and reportedly also targeted Briar and Bridgefy. Android developer verification began in four countries on 30 September 2026. (High confidence)

**Biggest uncertainty:** whether developers of non-custodial privacy software can be convicted for how strangers use it. The Storm ruling, the Sky ECC trial in Paris and the Durov case all bear on this, and none had a verifiable final outcome on 25 December 2026.

### Dates to track

| Date | Event | Source |
|---|---|---|
| 3 Jan 2027, 12:00 CET | NLnet Restack call closes (€5,000–50,000) | [NLnet](https://nlnet.nl/restack/) **[P]** |
| 8 Jan 2027 | Storm acquittal ruling | [The Block](https://theblock.co/news/regulation/2026-12-15-us-court-jan-8-oral-ruling-tornado-cash-roman-storm-455725) **[S]** |
| Jan 2027 | Lithuanian Council presidency inherits the CSA file | [CDT](https://cdt.org/insights/csar-a-year-in-review-what-happened-and-what-comes-next/) **[S]** |
| 26 Apr 2027 | Storm retrial on two deadlocked counts | [The Block](https://theblock.co/news/regulation/2026-12-15-us-court-jan-8-oral-ruling-tornado-cash-roman-storm-455725) **[S]** |
| 2027 | Android developer verification goes global | [Google](https://developer.android.com/developer-verification/guides?hl=en) **[Snip]** |
| 7 Sep 2027 | WhatsApp call interoperability due under the DMA | [Commission](https://digital-markets-act.ec.europa.eu/messaging-interoperability_en) **[P]** |
| 11 Dec 2027 | Main CRA obligations apply | [Commission](https://digital-strategy.ec.europa.eu/en/library/commission-publishes-new-guidance-support-timely-cyber-resilience-act-implementation) **[Snip]** |
| 3 Apr 2028 | EU interim scanning derogation expires | [eucrim](https://eucrim.eu/news/interim-rules-on-voluntary-csam-detection-reinstated-until-2028/pdf/) **[S]** |

---

# Part A: Community

## A1. What people praise and complain about, per product

| Product | Praised for | Complaints | Status, December 2026 |
|---|---|---|---|
| **Signal** | "Unbeatable" UX and reliability ([HN, Jul 2025](https://news.ycombinator.com/item?id=44617309) **[F]**) | Centralised; phone number; Google/Apple push dependence; unpublished infrastructure code ([HN, Sep 2026](https://news.ycombinator.com/item?id=49689048) **[F]**); real-name profile exposed in community groups ([HN, Feb 2026](https://news.ycombinator.com/item?id=46949564) **[F]**) | Number-free sign-up in Android beta ([Privacy Guides, 16 Sep 2026](https://www.privacyguides.org/news/2026/09/16/signal-enables-phone-number-less-registration-in-beta.md) **[S]**). Backups on all platforms, with loss of the recovery key being permanent ([Signal](https://support.signal.org/hc/en-us/articles/9708267671322-Signal-Secure-Backup) **[Snip]**) |
| **Matrix / Element** | Self-hosting, institutional sovereignty, many communities under one login | Decryption errors, verification loops, slow clients, visible metadata, shifting architecture ([HN, Jul 2025](https://news.ycombinator.com/item?id=44617309), [HN, Nov 2025](https://news.ycombinator.com/item?id=45987179), [HN, Nov 2026](https://news.ycombinator.com/item?id=50558533) **[F]**) | European Commission rollout to 40,000+ staff, per a [title of the vendor's post](https://element.io/blog/how-the-european-commission-rolled-out-matrix-to-more-than-40-000-staff/) **[Snip]**; anonymous officials strongly criticised usability in October ([Brussels Signal](https://brusselssignal.eu/2026/10/eu-officials-dismiss-absolute-sht-alternative-to-microsoft-teams-imposed-by-brussels/) **[Snip]**) |
| **SimpleX** | No user identifiers; recommended by Privacy Guides | IP visible to servers unless Tor is used; VC money; voucher/token plan ([Privacy Guides forum, Oct–Nov 2025](https://discuss.privacyguides.net/t/simplex-chat-is-now-a-crypto-project-selling-tokens-and-nfts/32490) **[F]**) | Announced a foundation/company consortium in April 2026 and equity crowdfunding in August ([SimpleX](https://simplex.chat/blog/20260430-simplex-channels-v6-5-consortium-crowdfunding-freedom-of-speech.html) **[P]**) |
| **Session** | No phone number, onion routing | Removed forward secrecy in 2021 ([Privacy Guides](https://www.privacyguides.org/news/2025/12/03/session-messenger-adds-pfs-pqe-and-other-improvements/) **[Snip]**); impersonation and replay attacks shown on protocol V1 ([USENIX WOOT '26](https://www.usenix.org/conference/woot26/presentation/urushigaki) **[Snip]**) | All employees gone; 2–3 developers; V2 protocol still planned ([Session](https://getsession.org/the-future-of-session) **[P]**) |
| **Briar** | Works in shutdowns via Bluetooth, Wi-Fi and Tor; used in [Iran, Jan 2026](https://news.ycombinator.com/item?id=46638013) **[F]** | Battery drain, unreliable Android background operation, no attachments or account backup, hard contact adding | Maintenance mode since 9 July 2026, no funding ([Briar](https://briarproject.org/news/2026-maintenance-mode/) **[P]**) |
| **Delta Chat** | Best UX in one family's shutdown experience ([HN, Nov 2026](https://news.ycombinator.com/item?id=50405250) **[F]**) | No forward secrecy yet; email-style routing metadata ([Privacy Guides forum, Sep 2026](https://discuss.privacyguides.net/t/2026-instant-messenger-tier-list/40811) **[F]**) | Multi-relay onboarding; Autocrypt v2 with post-quantum cryptography, forward secrecy to come ([AlternativeTo, Nov 2026](https://alternativeto.net/news/2026/11/delta-chat-drops-unencrypted-email-adds-decentralized-onboarding-across-community-relays/) **[Snip]**) |
| **XMPP** | Mature, light, cheap to host | No single good cross-platform client; weak iOS/macOS; OMEMO key handling; extension fragmentation ([HN, Sep 2026](https://news.ycombinator.com/item?id=49697643) **[F]**) | Active, still niche |
| **Telegram** | Polished client, huge groups | Not end-to-end encrypted by default; since 2024 can disclose IP and phone number on valid legal requests ([404 Media](https://404media.co/telegram-changes-policy-says-it-will-provide-user-data-to-authorities) **[Snip]**) | French investigation still open at its second anniversary |
| **Discord** | Frictionless, voice and video, one login | Age verification; ID breach at a vendor, about 70,000 users ([TechCrunch, Mar 2026](https://techcrunch.com/2026/03/01/best-discord-alternatives-age-verification-identity-privacy) **[Snip]**) | Triggered a wave of sign-ups to alternatives |
| **Nostr** | Simple, censorship-resistant publishing | Permanent key loss, spam, direct-message metadata, patchy DM delivery ([community list](https://nostr.lucianmarin.com/post/f984eb1ea0879881d20c0cdc53dfd480a9e092f90f0bf106002aab3f45e4576a) **[Snip]**) | Mostly public posting |
| **Meshtastic** | Cheap, fun, off-grid | Short real-world range, low bandwidth, "non-serious" compared with Reticulum ([HN, May 2026](https://news.ycombinator.com/item?id=48299638) **[F]**); silent downgrade from public-key to channel encryption ([CVE-2025-53627](https://nvd.nist.gov/vuln/detail/CVE-2025-53627) **[Snip]**) | Growing hobby network |

**What Privacy Guides requires.** The site recommends only Signal, SimpleX and Briar. Its minimum criteria are open-source clients, no sharing of phone numbers or emails with contacts, default E2EE for private messages, E2EE support for all messages, forward secrecy, and a published independent audit. Decentralisation and open servers are "best case", not required ([Privacy Guides](https://www.privacyguides.org/en/real-time-communication/) **[P]**). This is the nearest thing to a community acceptance test.

## A2. Why people leave decentralized messengers

**Findings**

- A widely discussed July 2025 departure from Matrix cites client slowness, a broken room with no useful support, immature features in the new client, error-prone cross-verification, unencrypted metadata and spam. The author went back to XMPP ([blog](https://xn--gckvb8fzb.com/giving-up-on-element-and-matrixorg/) **[F]**).
- When Element announced mandatory device verification, one commenter had already moved a community back to IRC after "~monthly issues" with verification and decryption. Others defended the change as reasonable and said it now works well ([HN, Nov 2025](https://news.ycombinator.com/item?id=45987179) **[F]**).
- A Lemmy user reported failed decryption after changing phones and said Signal "just works" ([Lemmy, mid-2026](https://lemmy.world/comment/24840291) **[F]**).
- A Matrix Conference 2024 talk was devoted to the "Unable to decrypt" problem, which most long-term users have seen ([talk](https://cfp.matrix.org/matrixconf2024/talk/8BVVT3/) **[Snip]**).
- Users think in apps, not protocols: "People don't really sign up for protocols, they download apps" ([HN, Sep 2026](https://news.ycombinator.com/item?id=49697643) **[F]**).
- Briar's own diagnosis names platform limits: battery use and unreliable background operation on Android ([Briar](https://briarproject.org/news/2026-maintenance-mode/) **[P]**).

**What makes people move and stay**

- **Contacts first.** In the 60-person study, 50 participants said the tools they use most are the ones their contacts use ([S&P 2017 paper](https://www.ieee-security.org/TC/SP2017/papers/84.pdf), figure via [Help Net Security](https://www.helpnetsecurity.com/2017/06/02/secure-communication-tools/) **[Snip]**).
- **A push event.** Discord's age checks caused a large spike of matrix.org sign-ups in February 2026. Matrix's own post conceded that expected features such as voice channels, push-to-talk, game streaming and custom emoji were missing ([Matrix.org](https://matrix.org/blog/2026/02/welcome-discord/) **[P]**).
- **A committed organiser.** Success stories involve one person installing the app, setting up accounts and becoming reachable only there ([HN, Nov 2026](https://news.ycombinator.com/item?id=50405250) **[F]**).
- **Necessity.** Shutdowns convert people: Delta Chat on a local server stayed in use after Iran's blackout ended (same thread **[F]**).

**Inferences**

- **[Inf]** Launch by group, not by individual. The unit of adoption is a household, affinity group or community.
- **[Inf]** "Unable to decrypt" should count as a severity-one defect with a published rate, because it destroys trust in encryption itself.

**Gap:** I found no retention or churn data for any of these apps, and no study comparing Matrix, Briar and Signal directly.

## A3. Opinions by topic

| Topic | Where opinion sits | Confidence |
|---|---|---|
| **Phone numbers** | Strong opposition everywhere, from forums to field research. A minority defends them for contact discovery and spam cost ([HN, May 2026](https://news.ycombinator.com/item?id=48076217) **[F]**) | High |
| **Federation or P2P** | Truly split. Federation is criticised for metadata spread and slow evolution; P2P for battery and offline delivery; centralisation for being a single point of control | High that it is split |
| **Tokens and VC money** | Mostly hostile. In the SimpleX thread I would class about 9 of 17 participants as critical, 4 as conditional and 4 as supportive ([thread](https://discuss.privacyguides.net/t/simplex-chat-is-now-a-crypto-project-selling-tokens-and-nfts/32490) **[F]**, automated classification, approximate) | Medium |
| **Default E2EE** | Consensus requirement. 77% of people in the EU call encryption important ([FRA, n = 26,453](https://fra.europa.eu/en/news/2026/people-eu-value-encryption-and-express-concern-about-unauthorised-access-their-private) **[P]**) | High |
| **Mixnet or Tor** | Little community opinion found. Research: average delays of 1 s and 4 s kept a collaborative task usable, 7 s caused some difficulty, 10 s was detrimental ([arXiv 2601.17845](https://arxiv.org/abs/2601.17845) **[P]**, abstract only) | Low on opinion |
| **Licence** | AGPL is generally accepted. The contested part is a contributor agreement (CLA) that lets one company sell exceptions, as with Element ([Element](https://element.io/blog/element-to-adopt-agplv3/), [reactions](https://mastodon.social/@abbe98/111369223850617754) **[Snip]**) | Medium |
| **Electron or native** | Enthusiasts complain about memory and weak sandboxing ([Privacy Guides forum](https://discuss.privacyguides.net/t/is-signal-desktop-considered-safe-to-use/31764) **[Snip]**). Nothing suggests ordinary users choose on this | Medium |
| **Bridges** | Wanted as a way out of the network effect, and distrusted because they end E2EE at the bridge. Evidence is thin | Low |
| **Plugins** | The best evidence is an incident: Pidgin's plugin list carried a keylogger for over a month in 2024, distributed without source ([BleepingComputer](https://www.bleepingcomputer.com/news/security/malware-infiltrates-pidgin-messengers-official-plugin-repository/amp/) **[Snip]**) | High on the risk |
| **AI features** | Hostile in privacy circles. Signal's president calls OS-level agents "perilous" for encrypted apps ([Bloomberg, Jan 2026](https://www.bloomberg.com/news/articles/2026-01-20/ai-agents-perilous-for-secure-apps-such-as-signal-whittaker) **[Snip]**). AI-written code is also distrusted; Session states it accepts no unreviewed AI contributions ([Session](https://getsession.org/the-future-of-session) **[P]**) | Medium |
| **Key loss and recovery** | Both extremes are criticised: silent key loss (Matrix) and total loss without recourse (Nostr). Signal's user-held recovery key is becoming the reference model | Medium |
| **Another messenger?** | "We have way too many messengers already"; "Famous last words before some cryptographic related CVEs" ([Privacy Guides forum, Jul 2026](https://discuss.privacyguides.net/t/is-there-space-for-another-private-messaging-app/39295) **[F]**). Suggested gaps: a private Discord alternative, and something between Signal and Matrix | Medium |

**Verification UX is unsolved.** In 16 interviews on WhatsApp's key transparency, some participants dismissed the check as a "UI sham", and some felt less secure after using it. The authors recommend automating checks and explaining them ([PoPETs 2025](https://petsymposium.org/popets/2025/popets-2025-0170.pdf) **[P]**).

## A4. At-risk users compared with enthusiasts

| Need | At-risk users (field evidence) | Enthusiasts (forum evidence) |
|---|---|---|
| Identity | No phone number, pseudonyms inside large groups | No identifiers at all, own keys |
| Main threat | Seized phone, arrested member, infiltrator | Server metadata, global surveillance |
| Deletion | Remote delete by admins, timed messages, unsend | Forward secrecy as a protocol property |
| Appearance | Disguised icon, app not incriminating to possess | Rarely mentioned |
| Groups | Both 5-person cells and groups of up to 50,000 | Communities, spaces, bridges |
| Technology | Whatever everyone already has | Self-hosting, protocol choice, licence |
| Failure cost | Prison, outing, violence | Annoyance |

**Findings**

- **Hong Kong, 11 protesters (2021).** Telegram dominated because it was already installed, handled large groups and hid phone numbers. Signal was rejected over phone numbers and missing admin deletion. Participants wrongly believed Telegram groups could be end-to-end encrypted. The authors warn against treating the requests as a blueprint ([USENIX Security '21](https://arxiv.org/pdf/2105.14869) **[P]**).
- **UK climate movement, ethnography with 15 interviewees (2025).** Groups split across Signal, WhatsApp, Telegram and Slack because collective decisions were not followed. Some felt that having Signal installed was itself incriminating. Security advice from technical members sometimes caused shame and exclusion ([arXiv 2506.09719](https://arxiv.org/abs/2506.09719) **[P]**).
- **LGBTQ people in eight MENA countries (ARTICLE 19, 2024; 5,018 full survey responses, 93 interviews).** Sign-up and login methods were the most-cited cause of feeling unsafe (1,472 of 5,018). App cloaking was the main safety feature used (2,239 of 5,018). Timed or deleted media were used for safety by 600 of 2,264. Recommendations include discreet icons, stealth notifications, PIN-locked chats, and a self-destruct PIN that looks like a login error ([ARTICLE 19](https://www.article19.org/wp-content/uploads/2024/07/LGBTQ-MENA-Report-3-Recommendations.pdf) **[P]**). The sample was recruited partly through partner dating apps, so it is not representative.
- **ARTICLE 19 calls E2EE "the base"** and says it should not be seen as the pinnacle of safety (same report **[P]**).
- **Notifications leak.** FBI testimony in 2026 described recovering incoming Signal messages from an iPhone's notification storage after the app was removed ([9to5Mac](https://9to5mac.com/2026/04/09/fbi-used-iphone-notification-data-to-retrieve-deleted-signal-messages/) **[S]**).
- **Deletion can be cosmetic.** Signal's macOS app could keep deleted messages on disk for days because of database logging ([Privacy Guides, May 2026](https://www.privacyguides.org/news/2026/05/29/signal-macos-desktop-app-doesnt-actually-delete-messages-when-it-should.md) **[S]**).
- **Groups leak.** A June 2026 Minneapolis indictment quoted Signal group chats at length. How they were obtained is not stated; Freedom of the Press Foundation considers a seized device likely ([FPF](https://freedom.press/digisec/blog/signal-chats-cited-in-minneapolis-protest-indictment/) **[S]**), and undercover infiltration was also reported ([Inquirer](https://inquirer.com/news/nation-world/homeland-security-invstigation-left-wing-groups-minnesota-alex-pretti-killing-first-amendment-rights-protest-conspiracy-20260813.html) **[Snip]**).
- **Account takeover is the state-level attack.** Germany suspects Russia of a 2026 phishing campaign that used fake "Signal Support" messages to obtain PINs and link attacker devices, with at least 300 accounts estimated compromised ([SecurityWeek](https://securityweek.com/germany-suspects-russia-is-behind-signal-phishing-that-targeted-top-officials) **[Snip]**).

**What trainers advise**

- FPF: strong alphanumeric passcode, updated devices, small sensitive groups, disappearing messages, and a profile name chosen before joining a group ([FPF, 24 Jun 2026](https://freedom.press/digisec/blog/signal-chats-cited-in-minneapolis-protest-indictment/) **[S]**).
- EFF: check default encryption, metadata and whether contacts use the app. It also warns that **a small user base can itself expose users** if a government learns who uses the tool ([EFF, reviewed Aug 2024](https://ssd.eff.org/module/communicating-others) **[P]**).
- I did not find current messenger-specific guidance from Access Now or Tactical Tech.

**Inferences**

- **[Inf]** A niche "hacktivist" identity harms the people it means to protect. Boring branding and mainstream uses provide cover.
- **[Inf]** Duress features need care. A wipe can be treated as destroying evidence in some jurisdictions, and a well-known decoy mode stops deceiving. ARTICLE 19 itself expects police to learn cloaking tricks.

## A5. What earns trust and what destroys it

**Earns trust**

- Published independent audits and forward secrecy, both of which are Privacy Guides minimum criteria.
- Honest limits. Commenters credited Delta Chat for stating plainly that it lacks forward secrecy ([HN, Jun 2025](https://news.ycombinator.com/item?id=44335065) **[F]**). SimpleX was attacked because "no identifiers" was heard as "no IP exposure".
- Reproducible builds. Signal's desktop builds are criticised because reproducibility there is only experimental ([HN, Nov 2026](https://news.ycombinator.com/item?id=50328431) **[F]**).
- Public finances. Matrix's published loss figures give critics facts to work with ([annual report](https://matrix.org/blog/2026/03/annual-report/) **[P]**).

**Destroys trust**

| Event | Lesson |
|---|---|
| Session removed forward secrecy (2021) | Never remove a security property without a public decision record |
| SimpleX's token plan after users recalled denials | Do not deny future monetisation; publish the options early |
| ANOM was run by the FBI with a hidden master key ([Malwarebytes](https://www.malwarebytes.com/blog/reports/2022/07/how-the-fbi-quietly-added-itself-to-criminals-instant-message-conversations) **[Snip]**) | "Trust our app" is worthless without verifiable builds |
| Pidgin's plugin keylogger (2024) | Listing a plugin is an endorsement; require source |
| Signal's unanswered report on macOS deletion, disclosed after 180 days | A silent security inbox costs more than the bug |
| Telegram's September 2024 disclosure policy | Promises fail under legal pressure; hold no data instead |

**Gap:** I could not verify claims about trust lost through the Wickr and Keybase acquisitions.

---

# Part B: Legal and governance

## B1. European Union

### CSA Regulation ("Chat Control")

- **Two separate laws.** The *interim* derogation lets providers scan voluntarily. The *permanent* regulation is still being negotiated.
- **Interim.** It lapsed on 3 April 2026 and was reinstated by Regulation (EU) 2026/1881 of 24 July 2026, until 3 April 2028. **It does not apply to communications to which E2EE "is, has been, or will be applied"**, and it does not authorise client-side scanning ([eucrim](https://eucrim.eu/news/interim-rules-on-voluntary-csam-detection-reinstated-until-2028/pdf/) **[S]**).
- **Permanent.** The seventh trilogue on 8 December 2026 ended without agreement. The rejected Irish proposal combined voluntary scanning with "targeted" detection orders and was unclear about client-side scanning. References to age verification had already been deleted. A meeting to restart talks was called for 16 December ([CDT Europe, 15 Dec 2026](https://cdt.org/insights/csar-a-year-in-review-what-happened-and-what-comes-next/) **[S]**). I could not confirm its outcome.
- **Longer term.** The Commission's internal security strategy foresees a technology roadmap on access to encrypted data ([press release, 2025](https://ec.europa.eu/commission/presscorner/detail/en/ip_25_920), via [Reclaim The Net](https://reclaimthenet.org/eu-protecteu-strategy-encryption-backdoor-law-enforcement) **[S]**).

**[Inf]** There is no EU duty today to scan E2EE messages. Plan for risk-assessment and mitigation duties for providers, and avoid any central component that could be ordered to change what clients do.

### Digital Services Act (relay operators)

- Recital 29 lists interpersonal communication services among examples of "mere conduit". Classification depends on technical function, case by case ([DSA text](https://www.springlex.eu/en/packages/dsa/dsa-regulation/) **[P]**).
- Article 4 protects a conduit that does not initiate the transmission, select the receiver, or select or modify the content. It covers only storage that is intermediate, transient and no longer than reasonably necessary ([Article 4](https://www.springlex.eu/en/packages/dsa/dsa-regulation/article-4/) **[P]**).
- Recital 14 puts private messaging outside "online platform", but **public groups or open channels may bring platform duties**, including groups that admit members automatically (**[P]**).
- Micro and small enterprises are exempt from most platform duties ([Article 19](https://www.springlex.eu/en/packages/dsa/dsa-regulation/article-19/) **[P]**) and from annual transparency reports (recital 49). Points of contact and clear terms still apply to intermediary services, and non-EU providers need an EU legal representative (recitals 42–44).

**[Inf]** A relay that queues ciphertext briefly has a good mere-conduit argument. Long retention, public channel directories and media storage move an operator towards "hosting", with notice-and-action duties. Make these separate, optional roles. No case law on this was found.

### Cyber Resilience Act

Reporting duties have applied since 11 September 2026, and main obligations start on 11 December 2027. The final guidance is [C/2026/6013, 17 November 2026](http://data.europa.eu/eli/C/2026/6013/oj) **[P]**. It is the Commission's reading, not binding law.

| Situation | Role | Guidance point |
|---|---|---|
| Contributor who does not control releases | Not subject to the CRA | 48–49, 85 |
| Individual publishing unmonetised open source | Out of scope | 43, 53 |
| Legal person, unmonetised, sustained support, software intended for commercial use | Steward | 70–74 |
| Non-profit whose earnings all serve its objectives | Not placed on the market; steward duties | 66, 77 |
| Donations with no benefit attached | Unlikely to be commercial | 61 |
| Donors-only updates or fixes | Commercial | 62 |
| **Free app selling extra servers or dedicated addresses** | **Commercial, so manufacturer** | 54, Example 15 |
| Charging for the software or its binaries | Manufacturer | 51 |

- Stewards need a cybersecurity policy, must cooperate with authorities and, if they supply engineering, must report actively exploited vulnerabilities (point 82). They are [not subject to administrative fines](https://digital-strategy.ec.europa.eu/en/policies/cra-open-source) **[P]**.
- **[Inf]** Selling hosted relays inside the app through a for-profit company would make that company a manufacturer. Doing it through a non-profit fits point 66. This is the clearest structural choice in this document and deserves early counsel.

### Digital Markets Act

- Any provider operating, or planning to operate, in the EU can request WhatsApp interoperability free of charge, and Meta must fulfil a reasonable request within three months. One-to-one and group phases have passed their deadlines; calls are due by 7 September 2027 ([Commission](https://digital-markets-act.ec.europa.eu/messaging-interoperability_en) **[P]**).
- BirdyChat and Haiket were the first partners, in November 2025, and Meta requires the same level of E2EE ([Meta](https://about.fb.com/news/2025/11/messaging-interoperability-whatsapp-enables-third-party-chats-for-users-in-europe/) **[Snip]**). I found no new partners announced in 2026.
- **[Inf]** The DMA offers a lawful WhatsApp bridge, but only to an identifiable provider that signs terms and accepts Meta's metadata view. It suits an optional bridge operated by a legal entity, not the core network.

### France

Supplying encryption tools can require a prior declaration to the national agency ANSSI ([ANSSI](https://cyber.gouv.fr/controle-relatif-un-moyen-de-cryptologie) **[Snip]**). Three of the original Telegram accusations concerned undeclared cryptology ([Paris prosecutor, Aug 2024](https://www.tribunal-de-paris.justice.fr/sites/default/files/2024-08/2024-08-28%20-%20CP%20TELEGRAM%20mise%20en%20examen.pdf) **[Snip]**). I could not establish whether free software is exempt. **Ask French counsel before distributing there.**

## B2. United Kingdom

- **Scope.** A user-to-user service is regulated if it has a significant number of UK users, targets the UK, or poses a material risk of significant harm there ([OSA s.4](https://www.legislation.gov.uk/ukpga/2023/50/section/4) **[P]**).
- **Exemptions are narrow:** services offering only email, only SMS/MMS, or only one-to-one live voice, plus internal business services ([Schedule 1](https://www.legislation.gov.uk/ukpga/2023/50/schedule/1) **[P]**). General text messaging is not listed.
- **Technology notices.** Section 121 lets Ofcom require accredited technology to find child abuse content "whether communicated publicly or privately" ([s.121](https://www.legislation.gov.uk/ukpga/2023/50/section/121) **[P]**).
- **November 2026 position.** Ofcom said it has no powers to regulate devices and will not apply its measures where they would "materially compromise the security" of a service. It did not rule out future notices, and no tool had been accredited ([The Record, 16 Nov 2026](https://therecord.media/uk-ofcom-child-safety-rules-client-side-scanning-left-out) **[S]**).
- **Small services.** Expected basics are a documented risk assessment, clear terms, a complaints route, the ability to remove illegal content, and a named contact. No proactive scanning is required for small, low-risk services ([IFTAS, Jul 2025](https://about.iftas.org/2025/07/30/navigating-the-uk-online-safety-act/) **[S]**).
- **Relays.** Someone asked Ofcom in 2026 whether ActivityPub and AT Protocol relays, bridges and gateways, including Nostr, are in scope. I could not open the [response](https://www.ofcom.org.uk/siteassets/resources/documents/about-ofcom/foi/2026/august/social-web-infrastructure-including-activitypub-and-at-protocol-services.pdf) (HTTP 403). **Read this one manually.**

**[Inf]** A relay that sees only ciphertext cannot remove a specific illegal item on report, so UK relay operators sit in a genuinely unclear position.

## B3. United States

- **STOP CSAM Act: not law.** It was attached to the fiscal 2027 defence bill, which the House rejected 205–216 in mid-December. The text says encryption alone cannot create liability, but critics say encryption could still be used as evidence and the defence arises only at trial ([The Next Web](https://thenextweb.com/news/stop-csam-act-encryption-ndaa-stalls) **[S]**). Expect it to return in 2027.
- **CLARITY Act: stalled.** It includes developer protections but failed to advance in the Senate on 15 September 2026 ([Orrick, Oct 2026](https://www.orrick.com/en/Insights/2026/10/The-CLARITY-Act-Stalls-in-the-Senate-Whats-Next-for-Digital-Asset-Regulation) **[Snip]**). It concerns crypto, not messaging.
- **App-store age laws.** Texas's law is in force while litigation continues, and it treats anyone offering an app through a store as a developer with duties ([SCOTUSblog, Jul 2026](https://www.scotusblog.com/2026/07/supreme-court-allows-texas-to-enforce-law-requiring-age-verification-and-parental-consent-on-app/), [MoFo](https://www.mofo.com/resources/insights/251111-texas-targets-app-stores-with-new-accountability-law) **[Snip]**). I found nothing on open-source exemptions.
- **Encryption export.** Published source code is outside the export rules. Notification to BIS and the NSA coordinator is needed **only if the code uses "non-standard cryptography"** ([15 CFR 742.15(b)](https://www.law.cornell.edu/cfr/text/15/742.15) **[P]**), defined as proprietary or unpublished functionality, including algorithms not adopted by a standards body *and* not otherwise published ([15 CFR 772.1](https://www.law.cornell.edu/cfr/text/15/772.1) **[P]**).
- **[Inf]** Published protocols such as Signal's or MLS should need no notice. A new in-house protocol should be publicly specified before code release, and a one-time courtesy email is cheap insurance. Compiled binaries need separate analysis.
- **Relays.** EFF considers running a Tor relay lawful in the US, calls middle relays generally safe to run at home, and warns that **monitoring or logging users' traffic can itself create liability** ([EFF legal FAQ](https://www.eff.org/pages/legal-faq-tor-relay-operators) **[Snip]**).

## B4. Elsewhere

- **India.** On 23 July 2026 a Home Ministry unit ordered GitHub to remove three Bitchat repositories within three hours, citing obstruction of lawful interception. It used a provision without a hearing requirement ([Tech Policy Press](https://techpolicy.press/bitchat-github-takedown-shows-india-redrawing-its-perimeter-of-online-control) **[S]**). Notices reportedly also covered Briar and Bridgefy in app stores ([CyberPeace](https://cyberpeace.org/resources/blogs/when-bluetooth-became-a-battleground-inside-indias-bid-to-block-bitchat-briar-and-bridgefy) **[Snip]**). Repositories were still reachable the next day ([TechCrunch](https://techcrunch.com/2026/07/24/indias-move-against-jack-dorseys-bitchat-sparks-legal-debate/) **[Snip]**); the later state is unverified. The project added a [Radicle mirror](https://news.ycombinator.com/item?id=49047365).
- **Switzerland.** Not an automatic safe haven. A proposed surveillance ordinance would impose user identification; after criticism, a second consultation was announced in February 2026 ([Galaxus](https://www.galaxus.ch/en/page/vuepf-revision-federal-council-must-take-a-step-back-41558) **[Snip]**).
- **Australia.** Session moved its stewardship to Switzerland in 2024 after police visited an employee at home ([404 Media](https://404media.co/encrypted-chat-app-session-leaves-australia-after-visit-from-police-2) **[Snip]**).
- **Not covered:** Canada, Russia, China, Iran, Turkey and Brazil.

## B5. Developer liability cases

| Case | Status on 25 Dec 2026 | What drove it |
|---|---|---|
| **Samourai Wallet** (US) | Guilty pleas; five and four years, Nov 2025. No pardon found as of May 2026 | Over $6M in fees; transaction coordination; one founder marketed it on a darknet forum for "clean dirty BTC" and another publicly invited hackers to use it ([US attorney statement via IRS](https://www.irs.gov/node/153676) **[P]**, the government's account) |
| **Tornado Cash: Storm** (US) | Convicted on one count, Aug 2025; two counts deadlocked; ruling 8 Jan 2027; retrial 26 Apr 2027 | Alleged profit and continued promotion after knowing of criminal use. Defence: immutable, non-custodial code ([DEF](https://www.defieducationfund.org/u-s-v-storm-2026-update/) **[S]**, a pro-defence group) |
| **Tornado Cash: Pertsev** (NL) | 64 months in 2024; released with monitoring in 2025 to prepare an appeal ([The Block](https://www.theblock.co/news/regulation/2025-02-07-tornado-cash-developer-alexey-pertsev-gets-nod-for-conditional-release-from-prison-to-work-on-appeal-339401) **[Snip]**). No appeal ruling found | Money laundering |
| **Telegram / Durov** (France) | Under formal investigation since Aug 2024, reported still active in Aug 2026 ([BeInCrypto](https://beincrypto.com/france-telegram-case-durov-prosecution/) **[Snip]**); travel limits lifted | Alleged complicity in illegal activity on the platform, near-total non-response to investigators, and undeclared cryptology. **[Inf]** Most Telegram content is readable by the company, which sets it apart from an E2EE tool |
| **Sky ECC / Sky Global** (France) | Trial was scheduled for 26 Oct–18 Dec 2026 ([Actu-Juridique](https://www.actu-juridique.fr/droit-europeen-ue/le-proces-sky-ecc-fragilise-par-une-question-prejudicielle/) **[Snip]**). **Whether it took place, and any verdict, could not be verified** | Paid closed handsets; over 30 defendants |
| **EncroChat** (France) | Organisers' file reported open; no trial of the operators found | Same model |
| **Phantom Secure** (US) | CEO pleaded guilty, nine years ([OCCRP](https://occrp.org/en/project/the-crime-messenger/how-a-canadian-companys-encrypted-phones-ended-up-in-the-hands-of-criminals-around-the-world) **[Snip]**) | Knowing sale to traffickers |
| **Ghost** (Australia) | Developer charged 2024; outcome not found | Alleged purpose-built criminal platform |

**US prosecution policy.** In August 2025 the Justice Department's acting criminal chief said "merely writing code, without ill-intent, is not a crime", and that contributors without specific intent to assist crime are not liable. New charges under the knowing-criminal-funds limb of section 1960 will not be approved where software is truly decentralised, only automates peer-to-peer transactions, and no third party has custody ([DOJ](https://www.justice.gov/opa/speech/acting-assistant-attorney-general-matthew-r-galeotti-delivers-remarks-american) **[P]**). This is policy, not law. The same department still seeks to retry Storm.

**What separates general-purpose tools from prosecuted ones [Inf]**

| Safer | Riskier |
|---|---|
| Free, public, general audience | Expensive, closed, sold by referral |
| No money movement | Fees per transaction, mixing, custody |
| Published source and builds | Secret architecture |
| Documented lawful uses | Advertising "police-proof" |
| Holds no readable data and says so when asked | Holds data and ignores requests |
| Responds to lawful process in writing | Silence |
| Bans known criminal promotion in its own channels | Developers advising criminals |

No prosecution was found of developers of a free, general-purpose, open-source messenger solely for providing E2EE. That is absence of evidence in a limited search, not a guarantee.

### Messaging to avoid

- "Ungovernable", "untraceable", "police-proof", "beyond the law", "evade". The Indian order quoted the design's effect on interception, and the Samourai case quoted the founders' own words.
- Any joke or reply endorsing criminal use, by any maintainer, on any account.
- "Anonymous", "no metadata" or "no identifiers" without stating exactly what a relay sees.
- "Military-grade", "unhackable", "100% secure".

**Better framing [Inf]:** "resilient", "no single point of failure", "works when networks fail", "nobody, including us, can read your messages", "here is exactly what each server can see". In this project, "ungovernable" describes an architecture goal. As public copy it is a liability.

## B6. Legal structure and governance

- **Non-profit first.** The CRA guidance favours it (B1). SimpleX added a foundation late and called the pairing a consortium with perpetual, irrevocable terms.
- **Avoid single-company dependence.** In the 2025 financial year one member supplied 50% of the Matrix.org Foundation's revenue, and Element's in-kind support remained large and "unsustainable" in the Foundation's own words ([annual report](https://matrix.org/blog/2026/03/annual-report/) **[P]**). Its 2026 budget was $1.2M ([Oct 2026](https://matrix.org/blog/2026/10/30/conference-2026-wrap-up/) **[P]**).
- **Maintenance is the unfunded part.** The same foundation says money goes to features, not specification, moderation and upkeep.

**[Inf] Suggested shape, for counsel to test**

1. A European non-profit (Dutch *stichting*, German *gGmbH* or association, or similar) holds trademarks, signing keys and domains.
2. Relays are run by independent operators. The foundation runs few or none.
3. No CLA that permits proprietary relicensing. Use a Developer Certificate of Origin.
4. Release signing needs several people in several countries.
5. A written wind-down plan: users keep working if the entity disappears.

I did not research comparative foundation law, so point 1 is a starting list and not a recommendation.

## B7. Funders

| Funder | Status, December 2026 | Fit |
|---|---|---|
| **NLnet: Restack** | Open until 3 Jan 2027, 12:00 CET. €5,000–50,000, scalable. Results must be free software. **AI projects are generally out of scope** ([NLnet](https://nlnet.nl/restack/) **[P]**) | Best immediate fit |
| **NLnet: NGI Zero Commons Fund** | Ended; final call closed 1 June 2026 ([NLnet](https://nlnet.nl/news/2026/20260612-NGIZero-stocktaking.html) **[P]**) | Closed |
| **NLnet: CodeSupply, ELFA** | New programmes; CodeSupply had a first call to 3 Nov 2026 **[Snip]** | Check |
| **Open Technology Fund** (US) | Won in court in March 2026; received its FY2025 money by July 2026; government appeal listed as pending ([Clearinghouse](https://clearinghouse.net/case/46258/) **[Snip]**). FY2026 funding unverified | Good mission fit, high political risk; US-government money also alienates some users |
| **Sovereign Tech Agency** (Germany) | Active; recent awards include Flatpak and KDE ([Phoronix](https://phoronix.com/news/Sovereign-Tech-Agency-Flatpak) **[Snip]**) | Funds established infrastructure, so later |
| **EU Digital Commons EDIC** | Launched; first projects include a European Sovereign Tech Fund pilot ([NGI Commons, Apr 2026](https://commons.ngi.eu/2026/04/01/digital-commons-edic-takes-shape-with-more-countries-director-and-first-projects/) **[Snip]**) | Watch |
| **User donations** | Kept Session alive at 2–3 developers. Briar had no funding at all | Necessary, not sufficient |

**[Inf]** Apply for a narrow, reusable component (for example a transport abstraction library or a metadata-exposure test suite) rather than "a new messenger". Check NLnet's rules on AI-assisted development before applying, and disclose it; I verified only that AI projects are out of scope, not the policy on AI-written code.

## B8. Distribution risk

- **Android.** Developer verification has applied since 30 September 2026 in Brazil, Indonesia, Singapore and Thailand to installs from participating stores, with a global rollout planned for 2027. An "advanced flow" still lets users install unverified apps after enabling developer mode ([Google](https://developer.android.com/developer-verification/guides?hl=en) **[Snip]**). F-Droid and others urge developers not to register ([open letter, Feb 2026](https://f-droid.org/en/2026/02/24/open-letter-opposing-developer-verification.html) **[Snip]**).
- **Code hosting and domains.** Bitchat's repositories were targeted, and Telegram's `t.me` domain was suspended in July 2026 ([HN](https://news.ycombinator.com/item?id=48897878) **[F]**, cause not researched).
- **[Inf]** Plan mirrors from day one: a second forge, a self-hosted F-Droid repository, a Tor onion download site, and signatures that can be checked regardless of source.

---

# Synthesis

## Ranked requirements implied by the evidence

Rank reflects strength of evidence and cost of failure, not implementation order. "Basis" gives the main section.

| # | Requirement | Basis |
|---|---|---|
| 1 | **Messages arrive and decrypt.** Measure delivery and decryption failure from the first alpha; treat failures as severity one | A2 |
| 2 | **No phone number or email, ever**, for accounts or contacts | A3, A4 |
| 3 | **E2EE always on, with forward secrecy and post-compromise security.** No plaintext mode and no silent downgrade | A1, A3 |
| 4 | **Endpoint safety by default:** no message content in notifications, verified deletion from disk, disappearing messages, app lock | A4 |
| 5 | **Recovery that ordinary people can use:** a user-held recovery key, tested during onboarding, and simple device transfer | A2, A3 |
| 6 | **Hold no useful data.** Relays store ciphertext briefly; the protocol documents exactly what each party sees | B1, B5 |
| 7 | **One good client per platform with the same features** before other clients are encouraged | A2 |
| 8 | **Protection against account takeover:** visible linked devices, linking delays or alerts, no in-app "support" contact, phishing warnings | A4 |
| 9 | **Two group types:** small private groups with strong guarantees, and large pseudonymous groups with admin deletion and removal | A4 |
| 10 | **Honest exposure display:** show per chat which transport, relay, plugin or bridge can see what. This also delivers the transparency goal | A5 |
| 11 | **Published audit and reproducible builds before any claim of safety for at-risk users** | A3, A5 |
| 12 | **Non-profit steward, public accounts, no dominant funder** | B1, B6 |
| 13 | **Bridges off by default, clearly marked as ending E2EE**, run by users or identifiable operators | A3, B1 |
| 14 | **Plugins: source required, sandboxed, minimal permissions, no message access by default, revocable** | A3, A5 |
| 15 | **Censorship-resistant distribution:** several channels, signed, mirrored | B4, B8 |
| 16 | **Discreet mode:** alternative icon and name, silent notifications, locked chats; duress wipe as an opt-in with legal warnings | A4 |
| 17 | **Automatic key verification** with plain explanations; manual checks only for those who want them | A3 |
| 18 | **Selectable anonymity:** Tor or mixnet per chat, with added delay kept to about 4 seconds for live conversation | A3 |
| 19 | **Relay operator pack:** separate conduit and hosting roles, short default retention, template terms, contact page, legal notes by country | B1, B2 |
| 20 | **Offline transports (Bluetooth, Wi-Fi, LoRa) as degraded modes with honest range and capacity limits** | A1 |
| 21 | **Low battery use and dependable background delivery without Google**, tested on cheap phones | A1, A2 |
| 22 | **Security inbox with a published response time** | A5, B1 |

## Anti-requirements

1. **No token, coin, NFT, mixing or in-app payments.** Payments bring the exact legal exposure in B5 and the exact backlash in A3.
2. **No venture capital in the protocol steward.**
3. **No invented cryptography.** It costs trust and could trigger US notification duties.
4. **No AI features reading messages**, and no unreviewed AI-written code in security paths.
5. **No analytics by default**, and no logs that could be requested.
6. **No donor-only security updates.** This changes the CRA role.
7. **No paid servers sold inside the app through a for-profit entity** without CRA advice.
8. **No central switch** that could be ordered to disable, scan or alter clients.
9. **No default public directory of groups** run by the foundation.
10. **No outlaw branding.**
11. **No claim of anonymity** without a stated adversary.
12. **No launch to activists before an audit.** Say so on the download page.
13. **No removal of a security property without a public decision record.**

## Where communities truly disagree

| Question | Side one | Side two | Suggested stance **[Inf]** |
|---|---|---|---|
| Decentralise at all? | Central services are single points of control | Only central services evolve fast and just work | Independent relays with one tightly versioned protocol |
| Federation or P2P | Federation: offline delivery, institutions | P2P: no server to trust or seize | Relays store and forward; direct links when available |
| Third-party clients | Freedom and resilience | Uneven security and broken features | Open specification plus conformance tests |
| Bridges | The only realistic way past the network effect | They undermine E2EE and give false confidence | Optional, labelled, isolated |
| Message deletion | Remote delete protects people | It gives false security and enables abuse | Offer it; state its limits |
| Hiding the app | Life-saving for some | Can look suspicious; deception ages quickly | Opt-in |
| Spam control without phone numbers | Small payment or proof of work | Any cost excludes the poor or adds a payment trail | Contact by invitation first; rate limits at relays |
| Government funding | Pays for audits and independence from VCs | Seen as compromising | Accept with full disclosure and a cap per funder |
| AGPL or permissive | AGPL stops proprietary capture | Permissive maximises adoption and embedding | AGPL for applications; consider permissive for protocol libraries |
| Multi-device history | Expected by everyone | Each device widens the attack surface | Support it, limit history on new devices by default |
| Build something new? | Existing tools have structural flaws | Improve what exists | Reuse audited components; publish why each existing option was rejected |

The last row deserves a direct answer before coding starts. The strongest gap visible in this evidence is **a messenger that keeps working across internet, local and radio links, and shows users honestly who can see what**. Briar held part of that ground and is now in maintenance mode. Contributing to or reusing Briar, Delta Chat, SimpleX or Reticulum components should be examined first.

---

## What could not be verified

- Outcome or occurrence of the Sky ECC trial in Paris (October–December 2026).
- Outcome of the 16 December 2026 meeting on the CSA Regulation.
- Ofcom's 2026 answer on relays and bridges, and the text of its final technology-notice guidance (site returned 403).
- Pertsev's appeal, the Ghost case, and any Samourai pardon after May 2026.
- Whether French cryptology declarations apply to free software.
- Whether Signal's number-free registration has reached stable release or iOS.
- OTF's FY2026 funding and the state of the appeal.
- Whether GitHub finally complied with the Indian order.
- Sentiment on Reddit and most of Mastodon. GitHub issue trackers were not systematically reviewed.
- Community opinion on mixnets versus Tor, and on bridges: evidence found was thin.
- Quotes retrieved through an automated page reader may contain small wording errors. Check the original before publishing any quotation.

---

## Sources

**Law and official documents**
- CRA guidance, C/2026/6013: http://data.europa.eu/eli/C/2026/6013/oj
- Commission, CRA and open source: https://digital-strategy.ec.europa.eu/en/policies/cra-open-source
- Commission, CRA guidance page: https://digital-strategy.ec.europa.eu/en/library/commission-publishes-new-guidance-support-timely-cyber-resilience-act-implementation
- Digital Services Act: https://eur-lex.europa.eu/eli/reg/2022/2065/oj (read via https://www.springlex.eu/en/packages/dsa/dsa-regulation/)
- Commission, DMA messaging interoperability: https://digital-markets-act.ec.europa.eu/messaging-interoperability_en
- UK Online Safety Act 2023: https://www.legislation.gov.uk/ukpga/2023/50
- 15 CFR 742.15: https://www.law.cornell.edu/cfr/text/15/742.15
- 15 CFR 772.1: https://www.law.cornell.edu/cfr/text/15/772.1
- US DOJ speech, 21 Aug 2025: https://www.justice.gov/opa/speech/acting-assistant-attorney-general-matthew-r-galeotti-delivers-remarks-american
- Samourai sentencing statement: https://www.irs.gov/node/153676
- Paris prosecutor on Telegram: https://www.tribunal-de-paris.justice.fr/sites/default/files/2024-08/2024-08-28%20-%20CP%20TELEGRAM%20mise%20en%20examen.pdf
- ANSSI cryptology controls: https://cyber.gouv.fr/controle-relatif-un-moyen-de-cryptologie
- EU Fundamental Rights Agency survey: https://fra.europa.eu/en/news/2026/people-eu-value-encryption-and-express-concern-about-unauthorised-access-their-private

**Legal analysis and reporting**
- CDT Europe on the CSA Regulation: https://cdt.org/insights/csar-a-year-in-review-what-happened-and-what-comes-next/
- eucrim on Regulation 2026/1881: https://eucrim.eu/news/interim-rules-on-voluntary-csam-detection-reinstated-until-2028/pdf/
- The Record on Ofcom: https://therecord.media/uk-ofcom-child-safety-rules-client-side-scanning-left-out
- IFTAS on the Online Safety Act: https://about.iftas.org/2025/07/30/navigating-the-uk-online-safety-act/
- The Next Web on STOP CSAM: https://thenextweb.com/news/stop-csam-act-encryption-ndaa-stalls
- Orrick on the CLARITY Act: https://www.orrick.com/en/Insights/2026/10/The-CLARITY-Act-Stalls-in-the-Senate-Whats-Next-for-Digital-Asset-Regulation
- The Block on Storm: https://theblock.co/news/regulation/2026-12-15-us-court-jan-8-oral-ruling-tornado-cash-roman-storm-455725
- DeFi Education Fund on Storm: https://www.defieducationfund.org/u-s-v-storm-2026-update/
- BeInCrypto on Durov: https://beincrypto.com/france-telegram-case-durov-prosecution/
- Actu-Juridique on Sky ECC: https://www.actu-juridique.fr/droit-europeen-ue/le-proces-sky-ecc-fragilise-par-une-question-prejudicielle/
- Tech Policy Press on Bitchat: https://techpolicy.press/bitchat-github-takedown-shows-india-redrawing-its-perimeter-of-online-control
- EFF Tor legal FAQ: https://www.eff.org/pages/legal-faq-tor-relay-operators
- Clearinghouse, OTF v. Lake: https://clearinghouse.net/case/46258/

**Studies and trainer guidance**
- Obstacles to the Adoption of Secure Communication Tools (S&P 2017): https://www.ieee-security.org/TC/SP2017/papers/84.pdf
- Collective Information Security in Large-Scale Urban Protests (USENIX Security 2021): https://arxiv.org/abs/2105.14869
- On the Virtues of Information Security in the UK Climate Movement (2025): https://arxiv.org/abs/2506.09719
- User Perceptions of Key Transparency in WhatsApp (PoPETs 2025): https://petsymposium.org/popets/2025/popets-2025-0170.pdf
- A Usability Perspective on Mixnet Latency (2026): https://arxiv.org/abs/2601.17845
- Practical Attacks on Session (WOOT 2026): https://www.usenix.org/conference/woot26/presentation/urushigaki
- ARTICLE 19 recommendations (2024): https://www.article19.org/wp-content/uploads/2024/07/LGBTQ-MENA-Report-3-Recommendations.pdf
- EFF Surveillance Self-Defense: https://ssd.eff.org/module/communicating-others
- Freedom of the Press Foundation: https://freedom.press/digisec/blog/signal-chats-cited-in-minneapolis-protest-indictment/

**Projects and funders**
- Privacy Guides recommendations: https://www.privacyguides.org/en/real-time-communication/
- Privacy Guides on number-free Signal: https://www.privacyguides.org/news/2026/09/16/signal-enables-phone-number-less-registration-in-beta.md
- Privacy Guides on Signal macOS deletion: https://www.privacyguides.org/news/2026/05/29/signal-macos-desktop-app-doesnt-actually-delete-messages-when-it-should.md
- 9to5Mac on notification data: https://9to5mac.com/2026/04/09/fbi-used-iphone-notification-data-to-retrieve-deleted-signal-messages/
- Briar maintenance mode: https://briarproject.org/news/2026-maintenance-mode/
- The future of Session: https://getsession.org/the-future-of-session
- SimpleX consortium: https://simplex.chat/blog/20260430-simplex-channels-v6-5-consortium-crowdfunding-freedom-of-speech.html
- Matrix.org annual report: https://matrix.org/blog/2026/03/annual-report/
- Matrix Conference 2026 wrap-up: https://matrix.org/blog/2026/10/30/conference-2026-wrap-up/
- Matrix.org on Discord users: https://matrix.org/blog/2026/02/welcome-discord/
- XMPP traction post: https://gultsch.de/posts/how-do-we-gain-traction/
- NLnet Restack: https://nlnet.nl/restack/
- NLnet NGI Zero stocktaking: https://nlnet.nl/news/2026/20260612-NGIZero-stocktaking.html
- Android developer verification: https://developer.android.com/developer-verification/guides?hl=en
- F-Droid open letter: https://f-droid.org/en/2026/02/24/open-letter-opposing-developer-verification.html

**Forum threads (opinion)**
- HN: [44617309](https://news.ycombinator.com/item?id=44617309), [44335065](https://news.ycombinator.com/item?id=44335065), [45987179](https://news.ycombinator.com/item?id=45987179), [46949564](https://news.ycombinator.com/item?id=46949564), [48299638](https://news.ycombinator.com/item?id=48299638), [48919869](https://news.ycombinator.com/item?id=48919869), [49689048](https://news.ycombinator.com/item?id=49689048), [49697643](https://news.ycombinator.com/item?id=49697643), [50405250](https://news.ycombinator.com/item?id=50405250), [50558533](https://news.ycombinator.com/item?id=50558533)
- Privacy Guides forum: [SimpleX vouchers](https://discuss.privacyguides.net/t/simplex-chat-is-now-a-crypto-project-selling-tokens-and-nfts/32490), [another messaging app?](https://discuss.privacyguides.net/t/is-there-space-for-another-private-messaging-app/39295), [2026 tier list](https://discuss.privacyguides.net/t/2026-instant-messenger-tier-list/40811)
- Lemmy: https://lemmy.world/comment/24840291

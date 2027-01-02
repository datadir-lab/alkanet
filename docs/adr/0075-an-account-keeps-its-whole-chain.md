# 0075. An account keeps its whole chain

- **Status:** Proposed
- **Date:** 2027-01-02
- **Enforced by:** `a_contact_learns_a_new_term_from_only_that_term`,
  `a_partial_proof_that_does_not_follow_what_is_known_is_refused`,
  `a_replaced_phrase_cannot_come_back_in_a_partial_proof`,
  `a_contact_is_shown_only_the_terms_it_misses_in_one_event`,
  `a_contact_still_behind_a_day_later_gets_the_whole_chain`

## Context

An account proof is every term since the first one, and the current device list (spec about several devices,
section 3). The device list is always only the current one, at most 5 devices, so only terms grow. A term is made
only when the person types the recovery phrase: to replace it, to move the main role, or once to migrate to a
phrase. Each term is about 5.4 KB, a device about 5.5 KB, the list signature about 5.4 KB. With 5 devices, a whole
proof stops fitting one event (65,466 bytes) at about 5 terms, and a card stops fitting one relay frame (80,200
bytes) at about 7 terms (#104).

A signed checkpoint that squashes the old terms was asked for. It is not safe:

- A stranger trusts only the account id, the first recovery key. To trust the current recovery key, it needs
  every signature of the chain, or one signature by the first key. ML-DSA signatures do not aggregate.
- A checkpoint signed by the current recovery key proves nothing to a stranger, who cannot check that key.
- A checkpoint signed by the first key needs that key, which is on paper for new accounts and deleted for accounts
  that migrated to a phrase.
- The first key is replaced exactly when it leaked. Today a thief with the old phrase can only fork at term 2, and
  every contact who knows the real term 2 sees a conflict and blocks (T41). With a first-key checkpoint the thief
  could jump to any term without a visible conflict.
- Prior art agrees: KERI and did:plc replay the key log from the start; did:plc settles forks with a central
  directory. Keybase's only "squash" is an account reset, which makes the person a stranger to every contact.

## Decision

- An account keeps its whole chain, from the first term. There is no checkpoint.
- A contact who names an older list of ours (every event names it, ADR-0072 and section 3) is shown only the terms
  after the term that it names, and our list: a partial proof. It is a `Proof` whose first term number is above 1,
  or that has no terms when only the list is new. The content of kind 5 stays an introduction with a proof.
- `Account::learn` accepts a partial proof only when its first term is a term we know or the one right after our
  last one. It puts our known terms in front and checks the result as a whole proof from the account id: a term
  that does not follow, or a gap, is `Invalid`; a different valid term for a number we know is still `Conflict`.
- A partial proof names no account. Strangers (hello, card, introduction, a contact we do not know the account of)
  still need and get the whole chain.
- A contact who still names an older list of ours a day after we showed it, within two days, is shown the whole
  chain. An older version refuses a partial proof as `Invalid` (counted, no news) and heals this way; so does a
  contact whose partial proof a relay dropped.

## Consequences

- No new cryptography and no new trust rule: a partial proof is checked from a term the reader already trusts.
  The safety number never changes. T41 holds.
- A resend to a contact is usually 0 or 1 term: about 38 KB with 5 devices, always one event.
- A whole proof still grows by about 5.4 KB per term. Cards at a public address stop fitting one relay frame after
  about 7 terms; that is separate work, and such a card is refused with a clear error until then. Realistic
  accounts have 1 to 3 terms for years, because every term needs the typed phrase.
- A contact on an older version gets our news up to a day later.

## Alternatives

- A checkpoint signed by the first key: impossible for migrated accounts, and it weakens T41 (see Context).
- A checkpoint signed by the current recovery key: strangers cannot check it.
- Renewing the account after 4 terms: the last recovery key of the old chain signs "this account continues as
  <new id>", and the current phrase key becomes the new account id. Proofs and cards would always stay small, but
  the safety number and the public address would change at each renewal, verified contacts would compare again,
  and it needs a new message kind, a new signed statement and an outside review. This is the way out if accounts
  ever get near `MAX_TERMS` (100).

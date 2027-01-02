# 0068. The recovery phrase is 12 words from the EFF list

- **Status:** Proposed
- **Date:** 2027-01-01
- **Enforced by:** `the_vectors_never_change`, `the_phrase_writes_and_reads_the_vectors`, `the_word_list_is_the_eff_large_list`, `a_restored_key_is_the_same_as_one_from_the_phrase`, `the_key_is_made_quickly`, `each_use_of_a_phrase_gets_other_bytes`, `every_phrase_is_read_back_the_same`, `a_phrase_needs_exactly_12_words`, `an_unknown_word_is_named_by_its_position_only`, `a_number_above_155_bits_is_refused`, `a_wrong_or_swapped_word_fails_the_checksum`, `case_and_spaces_between_words_do_not_matter`, `the_phrase_never_prints_its_words`, `a_restart_before_the_check_shows_the_same_words`, `right_words_delete_the_phrase_and_the_recovery_key`

## Context

The recovery key of an account (ADR-0022, ADR-0024) is written down on paper as a phrase and kept for years.
The phrase must give the same key on every device and in every version, and a typing mistake must be caught
before it gives another key. The spec `docs/specs/2026-12-26-several-devices.md` asks for 12 words.

## Decision

1. A phrase is 16 random bytes E from the `Random` port and a 27-bit checksum C, the first 27 bits of
   SHA-256(`"Alkanet phrase check 1"` || E). N = E·2^27 + C has 155 bits.
2. N is written in base 7776, most significant digit first, one word of the EFF large word list per digit:
   always 12 words. Reading accepts any case and any spaces, tabs or line breaks between words, and refuses
   anything else: not 12 words, a word not on the list (named by position only), N ≥ 2^155, a wrong checksum.
3. The recovery key is HKDF-SHA256 (RFC 5869) of E with an empty salt and the label
   `"Alkanet recovery key 1"`, 64 bytes: 32 for Curve25519 and 32 for the ML-DSA-65 seed of FIPS 204
   `KeyGen_internal`. That is the layout a saved key has, so it is expanded by the same code.
4. Every use of a phrase has its own label, listed in `src/crypto/adapters/signal/src/phrase.rs`. The backup of
   contacts will use `"Alkanet backup key 1"`. Labels and format never change. A new format needs a new word
   count or a marker, so that old phrases are still read.
5. Nobody can choose the words: no interface takes chosen bytes or words to make a phrase.
6. The exact format: `docs/protocol/recovery-phrase.md`. Fixed vectors in
   `src/crypto/adapters/signal/tests/phrase_vectors.txt` lock the words, the derived bytes and the public key.
7. Until the person wrote the phrase down, the device keeps its 16 bytes E, sealed in the vault like every
   saved part, never the derived key: a key cannot be shown as words again. After the check of three words,
   E and the key are deleted from memory and from what is saved (spec about several devices, section 2).

## Consequences

- A library update that changes the words or the key fails the vectors.
- The words are English. People who do not read English copy them letter by letter. A list in another language
  would be another format.
- The EFF list promises no unique prefixes, so the app does not complete words from a prefix.
- Photo scanners that look for wallet words do not look for this list, but scanners that read all text still
  find it (T44). This is partial help only.
- The method needs the outside review (#52) before a release.

## Alternatives

- BIP39: the same checksum idea, but its 2048 words are what wallet stealers search for in photos, and its
  key function is made for wallets. 12 BIP39 words hold 128 bits with a 4-bit checksum; a 27-bit checksum
  catches far more typing mistakes.
- A slow key function (Argon2): the 128 bits are random, so guessing needs about 2^128 tries anyway. A slow
  function would only cost low-end devices time and memory. It would be needed if people chose their words,
  which is why nobody can.
- 24 words: more to copy for no real gain over 128 random bits.

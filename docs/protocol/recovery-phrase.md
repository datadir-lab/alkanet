# Recovery phrase, version 1

The recovery phrase stands for the recovery key of an account (ADR-0022, ADR-0068). People keep it on paper
for years, so this format never changes. The reference is `Phrase` in `src/identity/core/src/phrase.rs`
and `src/crypto/adapters/signal/src/phrase.rs`.

## Words

1. E is 16 random bytes (128 bits) from the `Random` port. Nobody chooses them.
2. C is the first 27 bits of SHA-256(`"Alkanet phrase check 1"` || E), the label as ASCII bytes.
3. N = E·2^27 + C, with E read as a big-endian number. N has 155 bits.
4. N is written in base 7776, most significant digit first, always 12 digits (7776^12 > 2^155). Digit d is
   word number d, from 0, of `src/identity/core/src/eff_large_wordlist.txt`: the EFF large word list,
   7776 words in their order.
5. The words are shown in lower case with one space between them.

## Reading

1. Upper and lower case are the same. Any spaces, tabs or line breaks between words are one space.
2. Refused: not exactly 12 words; a word not on the list (the error gives its position, never the word);
   N ≥ 2^155; C does not match E. Nothing is guessed or corrected.

## Keys

HKDF-SHA256 (RFC 5869) with input key material E and an empty salt. The label picks the use:

| Label | Use | Bytes |
|---|---|---|
| `Alkanet recovery key 1` | Recovery key: bytes 0-31 are the Curve25519 private key, bytes 32-63 the ML-DSA-65 seed ξ (FIPS 204 `KeyGen_internal`) | 64 |
| `Alkanet backup key 1` | Reserved for the encrypted backup of contacts | |

The public key of the account is SHA-256(`"Alkanet public key 1"` || Curve25519 public key || ML-DSA-65
public key), as for every account key (ADR-0024).

## Accounts from before phrases

An account made before phrases has a random first recovery key, which no words can show. Its main device moves
it to a phrase once: it makes a new phrase, signs the next term (term 2) with the old recovery key, naming the
phrase key as recovery key and the same main key, and signs the device list again with `issue.term = 2`. The
account is still the first recovery key, so its safety code does not change. The old key is forgotten once
both are saved. Contacts check term 2 as any new term.

On the device, the recovery record (record 9) holds, after the record version: the old key as a sized field,
empty for phrases; then, only while the phrase is not written down, the byte 2 and the 16 bytes E. An older
record has the key and nothing after it.

## Vectors

`src/crypto/adapters/signal/tests/phrase_vectors.txt` holds E, the words, the 64 bytes and the public key
for fixed test values. They are not real phrases.

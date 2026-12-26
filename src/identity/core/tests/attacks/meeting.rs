// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Attacks at the start of a chat. Ada made an invite with `KEYS`, and Ben used it.

use crate::people::*;
use alkanet_crypto_core::{IdentitySigner, PublicKey, Signer};
use alkanet_identity_core::{Account, Introduction, Meeting, Proof, Refused};

const KEYS: &[u8] = b"public keys of one invite";
const BEN_PHRASE: Key = Key(20);

fn ada() -> Proof {
    Hand::create(PHRASE, PHONE).list(PHONE, 1, NOW, &[PHONE, LAPTOP])
}

fn show(proof: Proof, to: Key, keys: &[u8], device: Key) -> Introduction {
    Introduction::sign(proof, &to.public(), keys, &device, &mut NotRandom)
}

/// Whether Ben accepts it from a device, if the invite named Ada.
fn ben_accepts(shown: Introduction, device: Key) -> bool {
    let (me, ada) = (BEN_PHRASE.public(), PHRASE.public());
    let meeting = Meeting {
        me: &me,
        keys: KEYS,
        with: device.identity(),
        expected: Some(&ada),
    };
    shown.check(&meeting, NOW, &Checker).is_ok()
}

#[test]
fn ada_is_recognised_on_each_of_her_devices() {
    for device in [PHONE, LAPTOP] {
        assert!(ben_accepts(show(ada(), BEN_PHRASE, KEYS, device), device));
    }
}

#[test]
fn an_introduction_counts_for_one_chat_with_one_person() {
    for (to, keys, signer, device) in [
        // Ada wrote this to Eve, who passes it on.
        (EVIL, KEYS, PHONE, PHONE),
        // Eve put other keys into the invite.
        (BEN_PHRASE, &b"keys of someone in between"[..], PHONE, PHONE),
        (BEN_PHRASE, b"", PHONE, PHONE),
        // Eve does not have Ada's keys, or only those of one device.
        (BEN_PHRASE, KEYS, EVIL, PHONE),
        (BEN_PHRASE, KEYS, LAPTOP, PHONE),
        // Ada's introduction is true, but the chat is with Eve's device.
        (BEN_PHRASE, KEYS, PHONE, EVIL),
    ] {
        let shown = show(ada(), to, keys, signer);
        assert!(!ben_accepts(shown, device), "{to:?} {signer:?} {device:?}");
    }
}

#[test]
fn someone_else_cannot_answer_for_the_invited_account() {
    let eve = Hand::create(EVIL, EVIL).list(EVIL, 1, NOW, &[EVIL]);
    assert!(!ben_accepts(show(eve, BEN_PHRASE, KEYS, EVIL), EVIL));
}

/// Eve sends Ada her own introduction back.
#[test]
fn nobody_can_introduce_us_to_ourselves() {
    let me: PublicKey = PHRASE.public();
    let meeting = Meeting {
        me: &me,
        keys: KEYS,
        with: PHONE.identity(),
        expected: None,
    };
    let shown = show(ada(), PHRASE, KEYS, PHONE);
    assert_eq!(shown.check(&meeting, NOW, &Checker), Err(Refused::Invalid));
}

#[test]
fn an_introduction_survives_only_unchanged() {
    let good = show(ada(), BEN_PHRASE, KEYS, PHONE);
    let bytes = good.encode();
    assert_eq!(Introduction::decode(&bytes), Ok(good));
    for position in (0..bytes.len()).step_by(STEP) {
        let mut changed = bytes.clone();
        changed[position] ^= 1;
        let accepted = Introduction::decode(&changed).is_ok_and(|shown| ben_accepts(shown, PHONE));
        assert!(!accepted, "byte {position}");
        assert!(Introduction::decode(&bytes[..position]).is_err());
    }
}

/// The first term names the account. If it could name another one, a proof would seem to be about that.
#[test]
fn a_proof_is_about_the_account_that_signed_it() {
    let mut owner = Hand::create(PHRASE, PHONE);
    owner.terms = vec![term(&PHRASE.public(), 1, [NEW_PHRASE, PHONE], PHRASE)];
    let proof = owner.list(PHONE, 1, NOW, &[PHONE]);
    assert_eq!(proof.account(), Some(&NEW_PHRASE.public()));
    for id in [PHRASE, NEW_PHRASE] {
        let met = Account::meet(id.public(), proof.clone(), NOW, &Checker);
        assert_eq!(met, Err(Refused::Invalid));
    }
}

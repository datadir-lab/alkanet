// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Runs the fuzz check of the group member list on every pull request, without a nightly (ADR-0064): the
//! seed, every truncation and one-byte change of it, and seeded random inputs.

use alkanet_crypto_core::{PublicKey, Random as Randomness, Signer};
use alkanet_groups_core::{Change, ChangeId, Draft, GroupId, Kind, Role, encode_list};
use test_support::random::Random;
use test_support::seeds::for_each_seed;

const SEED: &[u8] = include_bytes!("../../corpus/members/vector-list");

/// A made-up person whose signature repeats their key and the statement. No real keys.
struct Person(u8);

impl Signer for Person {
    fn public(&self) -> PublicKey {
        PublicKey(vec![self.0; 4])
    }

    fn sign(&self, statement: &[u8], _: &mut dyn Randomness) -> Vec<u8> {
        [&[self.0; 4], statement].concat()
    }
}

struct Zeros;

impl Randomness for Zeros {
    fn fill(&mut self, bytes: &mut [u8]) {
        bytes.fill(0);
    }
}

fn sign(author: u8, others: &[&dyn Signer], id: u8, after: Option<&Change>, kind: Kind) -> Change {
    let draft = Draft {
        group: GroupId([9; 16]),
        id: ChangeId([id; 16]),
        parents: after.and_then(Change::key).into_iter().collect(),
        kind,
    };
    Change::sign(draft, &Person(author), others, &mut Zeros)
}

/// Person 1 creates a group, invites 2 as an owner and 3, both agree, and 1 and 2 remove 3. Every kind.
fn vector_list() -> Vec<u8> {
    let create = sign(1, &[], 1, None, Kind::Create);
    let invite = |who: u8, role, id, after| {
        let kind = Kind::Invite {
            who: Person(who).public(),
            role,
        };
        sign(1, &[], id, Some(after), kind)
    };
    let asks_2 = invite(2, Role::Owner, 2, &create);
    let agree = |who: u8, id, invite: &Change, after| {
        let kind = Kind::Agree {
            invite: invite.key().unwrap(),
        };
        sign(who, &[], id, Some(after), kind)
    };
    let joins_2 = agree(2, 3, &asks_2, &asks_2);
    let asks_3 = invite(3, Role::Member, 4, &joins_2);
    let joins_3 = agree(3, 5, &asks_3, &asks_3);
    let remove = Kind::Remove {
        who: Person(3).public(),
    };
    let out_3 = sign(1, &[&Person(2)], 6, Some(&joins_3), remove);
    let left = sign(2, &[], 7, Some(&out_3), Kind::Leave);
    encode_list(&[create, asks_2, joins_2, asks_3, joins_3, out_3, left]).unwrap()
}

#[test]
fn the_seed_corpus_holds_a_member_list_of_every_kind() {
    assert_eq!(SEED, vector_list(), "tests/fuzz/corpus/members/vector-list");
}

#[test]
fn damaged_member_lists_pass_the_fuzz_check() {
    fuzz_checks::members(SEED);
    for end in 0..SEED.len() {
        fuzz_checks::members(&SEED[..end]);
    }
    let mut changed = SEED.to_vec();
    for position in 0..SEED.len() {
        for value in [0, 1, 2, 5, 0x7F, 0x80, 0xFF] {
            changed[position] = value;
            fuzz_checks::members(&changed);
        }
        changed[position] = SEED[position];
    }
}

#[test]
fn random_bytes_pass_the_member_list_check() {
    for_each_seed(2_000, |seed| {
        let mut random = Random::new(seed);
        let mut bytes = vec![0; usize::try_from(random.below(600)).unwrap()];
        random.fill(&mut bytes);
        fuzz_checks::members(&bytes);
        // A known version and a small count, so that the changes are read.
        if bytes.len() > 3 {
            bytes[..3].copy_from_slice(&[1, 0, 1]);
            fuzz_checks::members(&bytes);
        }
    });
}

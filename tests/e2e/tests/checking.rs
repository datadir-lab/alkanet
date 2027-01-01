// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Someone in between, with real encryption and real codes. See ADR-0031.

use alkanet_messaging_core::{Check, Compared, State, Way, scan_text};
use e2e_tests::world::World;
use test_support::network::{Conditions, Node};

const CHECK: Check = Check {
    way: Way::Together,
    at: 1,
};

fn code(world: &mut World, who: Node) -> String {
    world.person(who).client.code().expect("it can be made")
}

fn compare(world: &mut World, who: Node, with: Node, code: &str) -> Compared {
    let with = world.person(with).me();
    let compared = world.person(who).client.compare(with, code, CHECK);
    compared.expect("they know each other")
}

/// Eve caught the invites, and passes every message on. Nothing in the chats looks wrong.
#[test]
fn someone_who_passes_everything_on_is_found_by_comparing() {
    let mut world = World::new(1, Conditions::PERFECT);
    let relay = world.add_relay();
    let [ana, ben, eve] = ["Ana", "Ben", "Eve"].map(|name| world.add_person(name, relay));
    world.introduce(ana, eve);
    world.introduce(eve, ben);
    world.write(ana, eve, "Is it you, Ben?");
    world.run_until("Eve has it", |world| world.received(eve, ana).len() == 1);
    world.write(eve, ben, "Is it you, Ben?");
    world.run_until("Ben has it", |world| {
        world.states(eve, ben) == [State::Delivered]
    });

    let (of_ana, of_ben, of_eve) = (
        code(&mut world, ana),
        code(&mut world, ben),
        code(&mut world, eve),
    );
    assert_eq!(compare(&mut world, ana, eve, &of_ben), Compared::Different);
    assert_eq!(compare(&mut world, ben, eve, &of_ana), Compared::Different);
    assert_eq!(compare(&mut world, ana, eve, &of_eve), Compared::Same);

    // Without anyone in between, both sides agree.
    let (cem, dana) = (
        world.add_person("Cem", relay),
        world.add_person("Dana", relay),
    );
    world.introduce(cem, dana);
    let (first, second) = (code(&mut world, cem), code(&mut world, dana));
    assert_eq!(compare(&mut world, cem, dana, &second), Compared::Same);
    assert_eq!(compare(&mut world, dana, cem, &first), Compared::Same);
}

/// Ben scans what Ana's screen shows: it counts as together. Eve's code in between does not match.
#[test]
fn a_scanned_code_finds_someone_in_between_and_counts_as_together() {
    let mut world = World::new(2, Conditions::PERFECT);
    let relay = world.add_relay();
    let [ana, ben, eve] = ["Ana", "Ben", "Eve"].map(|name| world.add_person(name, relay));
    world.introduce(ana, ben);
    world.introduce(ben, eve);
    let (shown, of_eve) = (scan_text(&code(&mut world, ana)), code(&mut world, eve));
    let (ana_id, eve_id) = (world.person(ana).me(), world.person(eve).me());
    let client = &mut world.person(ben).client;
    assert_eq!(
        client.compare_scanned(eve_id, &shown, 5),
        Ok(Compared::Different)
    );
    assert_eq!(
        client.compare_scanned(ana_id, "https://example.org", 5),
        Ok(Compared::NotACode)
    );
    assert_eq!(
        client.compare_scanned(ana_id, &of_eve, 5),
        Ok(Compared::NotACode)
    );
    assert_eq!(
        client.compare_scanned(ana_id, &shown, 5),
        Ok(Compared::Same)
    );
    let check = client.contacts()[&ana_id].check;
    assert_eq!(
        check,
        Some(Check {
            way: Way::Together,
            at: 5
        })
    );
}

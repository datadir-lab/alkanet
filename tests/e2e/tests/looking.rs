// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Enforces ADR-0057: looks slow down while a mailbox is empty, and only an envelope in that mailbox speeds it
//! up again.

use alkanet_envelope_core::Address;
use alkanet_routes_core::Mode::{self, Fast, Private};
use e2e_tests::world::World;
use std::time::Duration;
use test_support::network::{Conditions, Node};
use test_support::seeds::for_each_seed;

const HOUR: Duration = Duration::from_hours(1);
const MINUTE: Duration = Duration::from_mins(1);
/// Milliseconds a look may come later than its pause: the steps of the simulation and the way to the relay.
const LATE: u64 = 600;
const ANAS_RELAY: Node = Node(1_000);
/// Milliseconds after an envelope while a reply may come and pauses stay short.
const QUICK: u64 = 300_000;

/// Ana, with Ben and Cara as contacts. Ana receives at her own relay, so all looks there are hers.
fn ana_ben_and_cara(seed: u64, mode: Mode) -> (World, [Node; 3]) {
    let mut world = World::new(seed, Conditions::PERFECT);
    let relays = (world.add_relay(), world.add_relay());
    let ana = world.add_person("Ana", relays.0);
    let ben = world.add_person("Ben", relays.1);
    let cara = world.add_person("Cara", relays.1);
    world.introduce(ana, ben);
    world.introduce(ana, cara);
    for person in [ana, ben, cara] {
        world.set_routes(person, &[mode]);
    }
    world.run_for(HOUR);
    (world, [ana, ben, cara])
}

/// Ana's two mailboxes.
fn anas_mailboxes(world: &World) -> Vec<Address> {
    let mut addresses: Vec<Address> = world
        .looks
        .iter()
        .filter(|look| look.relay == ANAS_RELAY)
        .map(|look| look.address)
        .collect();
    addresses.sort_by_key(|address| address.0);
    addresses.dedup();
    assert_eq!(addresses.len(), 2, "one mailbox for each contact");
    addresses
}

/// The pauses between looks into a mailbox, from `since` on.
fn pauses(world: &World, address: Address, since: u64) -> Vec<u64> {
    timed_pauses(world, address, since)
        .into_iter()
        .map(|(_, pause)| pause)
        .collect()
}

/// The same, each with the moment when it began.
fn timed_pauses(world: &World, address: Address, since: u64) -> Vec<(u64, u64)> {
    let looks = world.looks.iter().filter(|look| look.address == address);
    let times: Vec<u64> = looks
        .map(|look| look.at)
        .filter(|at| *at >= since)
        .collect();
    times
        .windows(2)
        .map(|pair| (pair[0], pair[1] - pair[0]))
        .collect()
}

/// The pause after the `step`th empty answer in a row, before chance.
fn band(step: usize, mode: Mode) -> u64 {
    let (first, latest) = match mode {
        Fast => (2_000_u64, 60_000),
        Private => (8_000, 120_000),
    };
    first.saturating_mul(1 << step.min(20)).min(latest)
}

/// The pauses expected after an envelope was taken at `taken`: short for a while, then doubling.
fn bands_after(taken: u64, pauses: &[(u64, u64)], mode: Mode) -> Vec<u64> {
    let mut step = 0;
    let mut band_at = |at: u64| {
        step = if at < taken + QUICK { 1 } else { step + 1 };
        band(step - 1, mode)
    };
    pauses.iter().map(|(at, _)| band_at(*at)).collect()
}

/// Ben writes to Ana, and Ana's mailbox for Ben starts again with short pauses. Returns that mailbox, and the
/// pauses after the look that took the envelope, with the pauses expected before chance.
fn ben_writes(
    world: &mut World,
    [ana, ben, _]: [Node; 3],
    mode: Mode,
) -> (Address, Vec<(u64, u64)>) {
    let since = world.now();
    world.write(ben, ana, "hello");
    world.run_until("Ana has it", |world| world.received(ana, ben) == ["hello"]);
    world.run_for(MINUTE * 20);
    let mailboxes = anas_mailboxes(world);
    let restarted = mailboxes.iter().copied().find_map(|address| {
        let pauses = timed_pauses(world, address, since);
        // The envelope is confirmed at once, with the next look.
        let quick = pauses.iter().position(|(_, pause)| *pause < 1_000)?;
        let (taken, after) = (pauses[quick].0, &pauses[quick + 1..]);
        let bands = bands_after(taken, after, mode);
        Some((
            address,
            after.iter().map(|(_, pause)| *pause).zip(bands).collect(),
        ))
    });
    restarted.expect("ADR-0057: Ana's mailbox for Ben was looked into again at once")
}

#[test]
fn pauses_double_while_a_mailbox_is_empty() {
    let (mut world, people) = ana_ben_and_cara(1, Fast);
    let (_, pauses) = ben_writes(&mut world, people, Fast);
    assert!(pauses.len() > 10, "{pauses:?}");
    assert!(
        pauses
            .iter()
            .any(|(_, expected)| *expected == band(20, Fast)),
        "{pauses:?}"
    );
    for (step, (pause, band)) in pauses.into_iter().enumerate() {
        assert!(
            (band..=band + LATE).contains(&pause),
            "ADR-0057: pause {step} was {pause} ms, not {band} ms"
        );
    }
}

#[test]
fn only_the_mailbox_with_an_envelope_speeds_up() {
    let (mut world, people) = ana_ben_and_cara(2, Fast);
    let since = world.now();
    let (bens, _) = ben_writes(&mut world, people, Fast);
    let caras = anas_mailboxes(&world)
        .into_iter()
        .find(|address| *address != bens);
    let caras = pauses(&world, caras.expect("two mailboxes"), since);
    assert!(caras.len() > 15, "{caras:?}");
    assert!(
        caras.iter().all(|pause| *pause >= band(20, Fast)),
        "ADR-0057: Cara's mailbox looked sooner: {caras:?}"
    );
}

/// A relay that holds the mailbox of the contact and ours would see that our message and our look belong
/// together, and so who talks with whom (T63). Opening the app or reading would line our mailboxes up (T75).
#[test]
fn nothing_that_ana_does_speeds_up_her_looks() {
    let looks = |writes: bool| {
        let (mut world, [ana, ben, cara]) = ana_ben_and_cara(3, Fast);
        // No answer from Ben, and no receipt, which would be an envelope.
        world.set_routes(ben, &[]);
        let since = world.now();
        if writes {
            world.write(ana, ben, "are you there?");
            world.write(ana, ben, "hello?");
        }
        world.run_for(MINUTE * 10);
        assert_eq!(world.received(cara, ana), Vec::<String>::new());
        let looks = world.looks.iter().filter(|look| look.relay == ANAS_RELAY);
        looks
            .filter(|look| look.at >= since)
            .copied()
            .collect::<Vec<_>>()
    };
    let (quiet, written) = (looks(false), looks(true));
    assert!(quiet.len() >= 15, "{quiet:?}");
    assert_eq!(written.len(), quiet.len(), "ADR-0057: {written:?}");
    // Her messages take turns in the simulation, which moves her looks by a few milliseconds.
    for (written, quiet) in written.iter().zip(&quiet) {
        assert_eq!(written.address, quiet.address);
        assert!(
            written.at.abs_diff(quiet.at) < LATE,
            "ADR-0057: writing changed when Ana looks into her mailboxes: {written:?}, {quiet:?}"
        );
    }
}

#[test]
fn private_pauses_vary_by_chance_at_every_step() {
    for_each_seed(5, |seed| {
        let (mut world, people) = ana_ben_and_cara(seed, Private);
        let since = world.now() - 30 * 60_000;
        let mailboxes = anas_mailboxes(&world);
        let quiet: Vec<Vec<u64>> = mailboxes
            .iter()
            .map(|address| pauses(&world, *address, since))
            .collect();
        for pauses in &quiet {
            assert!(pauses.len() > 5, "{pauses:?}");
            let latest = band(20, Private);
            assert!(
                pauses
                    .iter()
                    .all(|pause| (latest..=2 * latest + LATE).contains(pause)),
                "ADR-0057: pauses outside {latest}..{} ms: {pauses:?}",
                2 * latest
            );
        }
        assert_ne!(
            quiet[0], quiet[1],
            "ADR-0057: two mailboxes paused alike (seed {seed})"
        );
        let (_, pauses) = ben_writes(&mut world, people, Private);
        assert!(pauses.len() > 8, "{pauses:?}");
        for (step, (pause, band)) in pauses.iter().enumerate() {
            assert!(
                (*band..=2 * band + LATE).contains(pause),
                "ADR-0057: pause {step} was {pause} ms, not {band} to {} ms (seed {seed})",
                2 * band
            );
        }
    });
}

#[test]
fn a_message_after_a_quiet_time_arrives_within_the_longest_pause() {
    for (mode, seed) in [(Fast, 4), (Private, 5)] {
        let (mut world, [ana, ben, _]) = ana_ben_and_cara(seed, mode);
        // The pauses reach the longest within minutes, and stay there all day.
        world.run_for(HOUR);
        let sent = world.now();
        world.write(ben, ana, "still there?");
        world.run_until("Ana has it", |world| {
            world.received(ana, ben) == ["still there?"]
        });
        let took = world.now() - sent;
        let latest = match mode {
            Fast => band(20, Fast),
            Private => 2 * band(20, Private),
        };
        assert!(took <= latest + LATE, "ADR-0057: {mode:?} took {took} ms");
    }
}

/// The first reply after a quiet time may wait for the longest pause. After that, both mailboxes stay quick
/// while the replies keep coming.
#[test]
fn replies_in_a_conversation_arrive_as_fast_as_before() {
    for gap in [5, 60] {
        let (mut world, [ana, ben, _]) = ana_ben_and_cara(6, Fast);
        let mut took = Vec::new();
        for turn in 0..8 {
            let (from, to) = if turn % 2 == 0 {
                (ben, ana)
            } else {
                (ana, ben)
            };
            let text = format!("message {turn}");
            let sent = world.now();
            world.write(from, to, &text);
            world.run_until("it arrives", |world| {
                world.received(to, from).last() == Some(&text)
            });
            took.push(world.now() - sent);
            world.run_for(Duration::from_secs(gap));
        }
        assert!(
            took[..2].iter().all(|took| *took <= band(20, Fast) + LATE),
            "{took:?}"
        );
        assert!(
            took[2..].iter().all(|took| *took <= band(0, Fast) + LATE),
            "ADR-0057: replies {gap} s apart took {took:?} ms"
        );
    }
}

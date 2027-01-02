// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The settings of a chat reach every own device, and a stricter mode from another device also holds what waits
//! (spec about several devices, section 5, and ADR-0013).

use crate::people::*;
use crate::plain;
use crate::syncing::{World, mode, once};
use alkanet_envelope_core::{Body, Envelope};
use alkanet_messaging_core::{Label, State};
use alkanet_relays_core::{Request, Response};
use alkanet_routes_core::Mode::{self, Fast, Private};

const DAY: u64 = 24 * 3_600_000;

#[test]
fn names_labels_and_receipts_reach_every_own_device() {
    let mut world = World::new();
    world
        .ana
        .client
        .name_contact(BEN, "Benjamin")
        .expect("it works");
    world
        .ana
        .client
        .label(BEN, Label::Pinned, true)
        .expect("it works");
    world
        .laptop
        .client
        .set_receipts(BEN, false)
        .expect("it works");
    world.travel(4, once);
    for someone in [&world.ana, &world.laptop] {
        let contact = &someone.client.contacts()[&BEN];
        assert_eq!(contact.name, "Benjamin");
        assert!(contact.labels.has(Label::Pinned));
        assert!(!contact.gets_receipts());
    }
    // Both rename at once: the name of the higher device identity, the laptop's, wins on both.
    world
        .ana
        .client
        .name_contact(BEN, "Ben (phone)")
        .expect("it works");
    world
        .laptop
        .client
        .name_contact(BEN, "Ben (laptop)")
        .expect("it works");
    let (from_phone, from_laptop) = (
        world.ana.exchange(Vec::new()),
        world.laptop.exchange(Vec::new()),
    );
    world.ana.exchange(from_laptop);
    world.laptop.exchange(from_phone);
    for someone in [&world.ana, &world.laptop] {
        assert_eq!(someone.client.contacts()[&BEN].name, "Ben (laptop)");
    }
}

/// Sends what is due with these routes. Messages that the relay should take are not taken.
fn due_sending(someone: &mut Someone, routes: &[Mode]) -> Vec<Mode> {
    let mut modes = Vec::new();
    for request in someone.act(|client, moment| client.due(moment, routes)) {
        if let Request::Drop { envelope } = plain::request(&request.bytes) {
            let envelope = Envelope::decode(&envelope).expect("it works");
            if matches!(body(&envelope), Body::Text(_)) {
                modes.push(request.mode);
            }
        }
        someone.act(|client, moment| client.answer(request.id, None, moment));
    }
    modes
}

#[test]
fn a_stricter_mode_from_another_device_also_holds_waiting_messages() {
    let mut world = World::new();
    world.laptop.write(BEN, "waits in fast").expect("it works");
    assert!(
        !due_sending(&mut world.laptop, &[Fast]).is_empty(),
        "it is tried, and fails"
    );
    world.ana.client.set_mode(BEN, Private).expect("it works");
    let settings = world.ana.exchange(Vec::new());
    world.laptop.now += 60_000;
    let answered = world
        .laptop
        .act(|client, moment| client.due(moment, &[Fast]));
    for request in answered {
        let answer = match plain::request(&request.bytes) {
            Request::Next { address, .. } => {
                let ours = settings.iter().find(|one| one.to == address);
                ours.map_or(Response::Empty, |one| Response::Envelope {
                    number: 1,
                    envelope: one.encode().expect("it works"),
                })
            }
            _ => Response::Empty,
        };
        let answer = plain::answer(&request.bytes, &answer);
        world
            .laptop
            .act(|client, moment| client.answer(request.id, Some(&answer), moment));
    }
    assert_eq!(mode(&world.laptop), Private);
    world.laptop.now += DAY;
    assert!(
        !due_sending(&mut world.laptop, &[Fast]).contains(&Fast),
        "not in fast any more"
    );
    let states = world.laptop.client.contacts()[&BEN].messages.iter();
    let waiting = states.filter(|message| message.state == State::Waiting);
    assert_eq!(waiting.count(), 1, "it waits for Tor");
}

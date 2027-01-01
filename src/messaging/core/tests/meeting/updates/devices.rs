// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Updates for a contact who has more than one device. See ADR-0066.

use crate::devices::{second_device, travel};
use crate::people::{ANA, BEN, Someone};
use alkanet_crypto_core::Identity;
use alkanet_envelope_core::Envelope;

const BEN_LAPTOP: Identity = Identity([23; 33]);

fn once(envelopes: Vec<Envelope>) -> Vec<Envelope> {
    envelopes
}

/// Every device of a chosen contact shows the update once, and it is the same copy on each of them.
#[test]
fn every_device_of_a_chosen_contact_shows_the_update() {
    let (mut ana, mut ben) = (Someone::new(ANA), Someone::new(BEN));
    let mut laptop = second_device(&mut ben, BEN_LAPTOP);
    travel(&mut [&mut ana, &mut ben, &mut laptop], 4, once);
    let invite = ana.invite();
    assert_eq!(ben.accept(&invite), Ok(ANA));
    travel(&mut [&mut ana, &mut ben, &mut laptop], 4, once);
    assert_eq!(ana.allow(BEN), Ok(()));
    travel(&mut [&mut ana, &mut ben, &mut laptop], 12, once);
    assert_eq!(ana.client.choose(BEN, true), Ok(()));
    let posted = ana.act(|client, moment| client.post("the first beans", moment));
    posted.expect("Ben is chosen");
    travel(&mut [&mut ana, &mut ben, &mut laptop], 12, once);
    let copies = [&ben, &laptop].map(|device| device.client.updates(device.now));
    for shown in &copies {
        assert_eq!(shown.len(), 1);
        let shown = (shown[0].text.as_str(), shown[0].from);
        assert_eq!(shown, ("the first beans", Some(ANA)));
    }
    assert_eq!(copies[0][0].place.1, copies[1][0].place.1, "one copy");
}

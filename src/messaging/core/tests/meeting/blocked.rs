// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What happens when an account contradicts itself.

use crate::people::*;
use crate::plain::{self, Counter};
use alkanet_crypto_core::Moment;
use alkanet_envelope_core::{Body, Envelope};
use alkanet_identity_core::{DeviceList, Introduction, Issue, Proof};
use alkanet_messaging_core::{Check, Client, CommandError, Request, Standing, Way};
use alkanet_relays_core::Request as RelayRequest;
use alkanet_routes_core::Mode::{Fast, Private};

/// The thief copied Ana's device, and signs another list with the number that Ben knows.
pub fn contradiction(ana: &mut Someone) -> Envelope {
    let (key, proof) = ana.stolen();
    let account = proof.account().expect("there is a term").clone();
    let issue = Issue {
        at: 2,
        ..proof.list.issue
    };
    let devices = proof.list.devices.clone();
    let list = DeviceList::sign(&account, issue, devices, &key, &mut Counter(0));
    let shown = Proof { list, ..proof };
    let shown = Introduction::sign(shown, &account, &[], &key, &mut Counter(0));
    from_ana(ana, Body::Account(shown.encode()))
}

#[test]
fn a_contradiction_blocks_the_chat_until_it_is_deleted() {
    let (mut ana, mut ben) = ana_and_ben();
    ben.client.set_mode(ANA, Private).unwrap();
    ben.write(ANA, "still waiting for Tor").unwrap();
    ben.client.set_mode(ANA, Fast).unwrap();
    let before = from_ana(&mut ana, Body::Text("before".to_owned()));
    ben.exchange(vec![before]);
    assert_eq!(ben.texts(ANA), ["before"]);

    let bad = contradiction(&mut ana);
    ben.exchange(vec![bad]);
    let blocked = |ben: &mut Someone| {
        assert_eq!(ben.standing(ANA), Some(Standing::Blocked));
        assert_eq!(ben.write(ANA, "secret"), Err(CommandError::Blocked));
        let compared = ben.client.compare(
            ANA,
            "",
            Check {
                way: Way::Call,
                at: 1,
            },
        );
        assert_eq!(compared, Err(CommandError::Blocked));
    };
    blocked(&mut ben);
    let after = from_ana(&mut ana, Body::Text("trust me".to_owned()));
    let all = [Fast, Private];
    ben.exchange(vec![after]);
    assert_eq!(ben.texts(ANA), ["before"]);
    ben.now += 60_000;
    let requests = ben.act(|client, moment| client.due(moment, &all));
    let sends =
        |request: &Request| matches!(plain::request(&request.bytes), RelayRequest::Drop { .. });
    assert!(!requests.iter().any(sends), "waiting messages stay here");

    let saved = ben.client.everything().unwrap();
    let mut random = Counter(9_000);
    let moment = Moment {
        now: ben.now,
        random: &mut random,
    };
    ben.client = Client::restore(&saved, moment).unwrap().unwrap();
    blocked(&mut ben);
}

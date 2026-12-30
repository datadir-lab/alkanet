// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What stays in memory after the app was locked. See ADR-0049.

use alkanet_crypto_core::Random;
use alkanet_crypto_signal::{SignalSessions, SystemRandom};
use alkanet_messaging_core::{Client, Profile};
use alkanet_messaging_driver::{Device, Nowhere, Surroundings, now};
use alkanet_routes_core::{Mode, with_key};
use std::sync::Mutex;
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

const PATIENCE: Duration = Duration::from_secs(30);

/// Says when it is dropped. It is kept next to the keys.
struct Watched(Sender<()>);

impl Random for Watched {
    fn fill(&mut self, bytes: &mut [u8]) {
        SystemRandom.fill(bytes);
    }
}

impl Drop for Watched {
    fn drop(&mut self) {
        let _ = self.0.send(());
    }
}

/// Over Tor, an answer can take minutes. The keys must not wait for it.
#[test]
fn keys_leave_the_memory_while_a_request_is_on_its_way() {
    let profile = Profile {
        name: "Ana".to_owned(),
        relay: with_key("127.0.0.1:1", [7; 32]),
    };
    let sessions = SignalSessions::new(&mut SystemRandom);
    let client = Client::new(sessions, profile, Mode::Fast, now(&mut SystemRandom));
    let (dropped, is_dropped) = channel();
    let (asked, is_asked) = channel();
    let (answer, answers) = channel::<()>();
    let (asked, answers) = (Mutex::new(asked), Mutex::new(answers));
    let device = Device::start(
        client,
        Surroundings {
            random: Box::new(Watched(dropped)),
            store: Box::new(Nowhere::default()),
            routes: vec![Mode::Fast],
            connection: Box::new(move |_| {
                let _ = asked.lock().unwrap().send(());
                // Until the end of the test.
                let _ = answers.lock().unwrap().recv();
                None
            }),
            changed: Box::new(|| ()),
        },
    );
    // Nobody can write without a mailbox, so the app asks for one.
    device.act(|client, moment| client.invite("Ben", moment).map(|_| ()).unwrap());
    is_asked.recv_timeout(PATIENCE).expect("a request is sent");
    drop(device);
    let gone = is_dropped.recv_timeout(Duration::from_secs(5));
    drop(answer);
    assert_eq!(gone, Ok(()), "the client is still in memory");
}

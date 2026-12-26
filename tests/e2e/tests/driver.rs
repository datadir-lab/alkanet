// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Two devices with real threads and clocks, and a relay in memory.

use alkanet_crypto_signal::{SignalSessions, SystemRandom};
use alkanet_messaging_core::{Client, Profile, State};
use alkanet_messaging_driver::Device;
use alkanet_relays_core::{Limits, Mailboxes};
use alkanet_routes_core::Mode;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

type Relay = Arc<Mutex<Mailboxes>>;

fn device(name: &str, relay: &Relay) -> (Device<SignalSessions>, Receiver<()>) {
    let profile = Profile {
        name: name.to_owned(),
        relay: "memory".to_owned(),
    };
    let sessions = SignalSessions::new(&mut SystemRandom);
    let client = Client::new(sessions, profile, Mode::Fast);
    let (sender, news) = channel();
    let relay = Arc::clone(relay);
    let device = Device::start(
        client,
        Box::new(SystemRandom),
        vec![Mode::Fast],
        Box::new(move |request| Some(relay.lock().ok()?.answer(&request.bytes, 1))),
        Box::new(move || {
            let _ = sender.send(());
        }),
    );
    (device, news)
}

fn wait(news: &Receiver<()>, reached: impl Fn() -> bool) {
    while !reached() {
        let news = news.recv_timeout(Duration::from_secs(20));
        news.expect("something changes within 20 seconds");
    }
}

#[test]
fn two_devices_talk_in_the_background() {
    let relay = Arc::new(Mutex::new(Mailboxes::new(Limits::default())));
    let ((ana, ana_news), (ben, ben_news)) = (device("Ana", &relay), device("Ben", &relay));
    let invite = ana.act(Client::invite).unwrap();
    let ana_identity = ben
        .act(|client, moment| client.accept(&invite, "Ana", moment))
        .unwrap();
    let ben_identity = ben.act(|client, _| client.me());
    wait(&ana_news, || {
        ana.act(|client, _| client.contacts().contains_key(&ben_identity))
    });

    ana.act(|client, moment| client.write(ben_identity, "hello", moment))
        .unwrap();
    let states = |device: &Device<SignalSessions>, with| {
        device.act(|client, _| {
            let messages = client.contacts()[&with].messages.iter();
            messages.map(|message| message.state).collect::<Vec<_>>()
        })
    };
    wait(&ben_news, || {
        states(&ben, ana_identity) == [State::Received]
    });
    wait(&ana_news, || {
        states(&ana, ben_identity) == [State::Delivered]
    });
}

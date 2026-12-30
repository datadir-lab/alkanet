// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Two devices with real threads and clocks, and a relay in memory.

use alkanet_crypto_signal::{SignalSessions, SystemRandom};
use alkanet_messaging_core::{Changes, Client, NotSaved, Place, Profile, State, Store};
use alkanet_messaging_driver::{Device, Nowhere, Surroundings, now};
use alkanet_routes_core::Mode;
use e2e_tests::online::NAMES;
use e2e_tests::relay::Relay;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

fn device(name: &str, relay: &Relay) -> (Device<SignalSessions>, Receiver<()>) {
    let profile = Profile {
        name: name.to_owned(),
        relay: relay.address("memory"),
    };
    let sessions = SignalSessions::new(&mut SystemRandom);
    let client = Client::new(sessions, profile, Mode::Fast, now(&mut SystemRandom));
    let (sender, news) = channel();
    let relay = relay.clone();
    let device = Device::start(
        client,
        Surroundings {
            random: Box::new(SystemRandom),
            store: Box::new(Nowhere::default()),
            routes: vec![Mode::Fast],
            connection: Box::new(move |request| relay.answer(&request.bytes, 1)),
            changed: Box::new(move || {
                let _ = sender.send(());
            }),
        },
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
    let relay = Relay::default();
    let ((ana, ana_news), (ben, ben_news)) = (device("Ana", &relay), device("Ben", &relay));
    let invite = ana
        .act(|client, moment| client.invite("Ben", moment))
        .unwrap();
    let ana_identity = ben
        .act(|client, moment| client.accept(&invite, NAMES, moment))
        .unwrap();
    let ben_identity = ben.act(|client, _| client.me());
    wait(&ana_news, || {
        ana.act(|client, moment| client.allow(ben_identity, moment))
            .is_ok()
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
    ben.act(|client, moment| client.write(ana_identity, "hi", moment))
        .unwrap();
    wait(&ana_news, || {
        states(&ana, ben_identity) == [State::Delivered, State::Received]
    });
}

/// A disk that is full until someone makes space.
struct FullDisk {
    full: Arc<AtomicBool>,
    tried: Sender<&'static str>,
}

impl Store for FullDisk {
    fn save(&mut self, _: &Changes) -> Result<(), NotSaved> {
        if self.full.load(Ordering::Relaxed) {
            let _ = self.tried.send("not saved");
            return Err(NotSaved("full".to_owned()));
        }
        let _ = self.tried.send("saved");
        Ok(())
    }

    fn read(&mut self, _: &Place) -> Result<Option<Vec<u8>>, NotSaved> {
        Ok(None)
    }
}

#[test]
fn nothing_is_sent_until_it_is_saved() {
    let (sender, events) = channel();
    let (tried, full) = (sender.clone(), Arc::new(AtomicBool::new(true)));
    let profile = Profile {
        name: "Ana".to_owned(),
        relay: Relay::default().address("memory"),
    };
    let client = Client::new(
        SignalSessions::new(&mut SystemRandom),
        profile,
        Mode::Fast,
        now(&mut SystemRandom),
    );
    let surroundings = Surroundings {
        random: Box::new(SystemRandom),
        store: Box::new(FullDisk {
            full: Arc::clone(&full),
            tried,
        }),
        routes: vec![Mode::Fast],
        connection: Box::new(move |_| {
            let _ = sender.send("sent");
            None
        }),
        changed: Box::new(|| {}),
    };
    let device = Device::start(client, surroundings);
    device
        .act(|client, moment| client.invite("Ben", moment))
        .unwrap();
    let next = || events.recv_timeout(Duration::from_secs(20)).unwrap();
    for _ in 0..5 {
        assert_eq!(next(), "not saved");
    }
    assert_eq!(device.problem(), Some(NotSaved("full".to_owned())));
    full.store(false, Ordering::Relaxed);
    let mut later = std::iter::repeat_with(next).skip_while(|event| *event == "not saved");
    assert_eq!((later.next(), later.next()), (Some("saved"), Some("sent")));
    assert_eq!(device.problem(), None);
}

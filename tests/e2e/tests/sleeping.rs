// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! ADR-0071: the driver sleeps until the client next has work, with real threads and clocks.

use alkanet_crypto_signal::{SignalSessions, SystemRandom};
use alkanet_messaging_core::{Changes, Client, NotSaved, Place, Profile, Store};
use alkanet_messaging_driver::{Device, Nowhere, Surroundings, now};
use alkanet_routes_core::Mode;
use e2e_tests::relay::Relay;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The shortest and the longest sleep of ADR-0071.
const MIN_PAUSE: Duration = Duration::from_millis(50);
const MAX_PAUSE: Duration = Duration::from_secs(30);
/// What a slow, shared test machine may add to a sleep.
const SLACK: Duration = Duration::from_millis(250);

/// What the background work of a device did, as seen from outside.
struct Seen {
    wakes: Receiver<Instant>,
    /// When each request left, in milliseconds of the real clock.
    sent: Receiver<u64>,
    /// Each time an answer was taken in.
    answered: Receiver<()>,
}

fn milliseconds() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    u64::try_from(since.as_millis()).unwrap()
}

fn device(store: Box<dyn Store + Send>) -> (Device<SignalSessions>, Seen) {
    let relay = Relay::default();
    let profile = Profile {
        name: "Ana".to_owned(),
        relay: relay.address("memory"),
    };
    let sessions = SignalSessions::new(&mut SystemRandom);
    let client = Client::new(sessions, profile, Mode::Fast, now(&mut SystemRandom));
    let (woke, wakes) = channel();
    let (sending, sent) = channel();
    let (answering, answered) = channel();
    let device = Device::start_counted(
        client,
        Surroundings {
            random: Box::new(SystemRandom),
            store,
            routes: vec![Mode::Fast],
            connection: Box::new(move |request| {
                let _ = sending.send(milliseconds());
                relay.answer(&request.bytes, 1)
            }),
            changed: Box::new(move || {
                let _ = answering.send(());
            }),
        },
        Box::new(move || {
            let _ = woke.send(Instant::now());
        }),
    );
    let seen = Seen {
        wakes,
        sent,
        answered,
    };
    (device, seen)
}

fn count(events: &Receiver<impl Sized>, during: Duration) -> usize {
    let until = Instant::now() + during;
    let mut seen = 0;
    while events
        .recv_timeout(until.saturating_duration_since(Instant::now()))
        .is_ok()
    {
        seen += 1;
    }
    seen
}

#[test]
fn an_idle_device_sleeps_until_it_has_work() {
    let (device, seen) = device(Box::new(Nowhere::default()));
    let next = device.act(|client, _| client.next_due(&[Mode::Fast]));
    assert_eq!(next, None, "ADR-0071: a new device has nothing to do");
    let _ = count(&seen.wakes, MIN_PAUSE * 2);
    let during = Duration::from_secs(2);
    let wakes = count(&seen.wakes, during);
    assert!(
        wakes <= 1,
        "ADR-0071: an idle device woke {wakes} times in {during:?}, more than once per {MAX_PAUSE:?}"
    );
    drop(device);
}

#[test]
fn a_due_look_leaves_at_its_moment() {
    let (device, seen) = device(Box::new(Nowhere::default()));
    device
        .act(|client, moment| client.invite("Ben", moment))
        .unwrap();
    // The first looks leave at once. Once every answer is in, the client names the moment of the next look. An
    // answer still on its way could change that moment, so we ask again until none is. A request that has just
    // left, before the connection saw it, shows as the moment the client gives up on it, 20 s later.
    let (mut sent, mut answered) = (0, 0);
    let next = loop {
        seen.answered.recv_timeout(MAX_PAUSE).unwrap();
        answered += 1;
        sent += seen.sent.try_iter().count();
        let asked = milliseconds();
        let next = device.act(|client, _| client.next_due(&[Mode::Fast]).unwrap());
        let left = seen.sent.try_iter().count();
        sent += left;
        if sent == answered && left == 0 && (asked + 1..asked + 10_000).contains(&next) {
            break next;
        }
    };
    let sent = seen.sent.recv_timeout(MAX_PAUSE).unwrap();
    let limit = u64::try_from((MIN_PAUSE + SLACK).as_millis()).unwrap();
    assert!(
        sent >= next,
        "ADR-0071: a look left {} ms early",
        next - sent
    );
    let late = sent - next;
    assert!(
        late <= limit,
        "ADR-0071: a look left {late} ms after its moment"
    );
}

#[test]
fn a_command_wakes_the_device_at_once() {
    let (device, seen) = device(Box::new(Nowhere::default()));
    let _ = count(&seen.wakes, MIN_PAUSE * 2);
    let (commanded, commanded_at) = (Instant::now(), milliseconds());
    device
        .act(|client, moment| client.invite("Ben", moment))
        .unwrap();
    let woke = seen.wakes.recv_timeout(MAX_PAUSE).unwrap();
    let took = woke.saturating_duration_since(commanded);
    assert!(
        took <= SLACK,
        "ADR-0071: a command woke the device after {took:?}"
    );
    let sent = seen.sent.recv_timeout(MAX_PAUSE).unwrap();
    let took = Duration::from_millis(sent.saturating_sub(commanded_at));
    assert!(
        took <= MIN_PAUSE + SLACK,
        "ADR-0071: the first look left after {took:?}"
    );
}

#[test]
fn a_dropped_device_stops_sleeping_at_once() {
    let (device, seen) = device(Box::new(Nowhere::default()));
    let _ = count(&seen.wakes, MIN_PAUSE * 2);
    let dropped = Instant::now();
    drop(device);
    // The background work drops the wake-up counter when it ends.
    loop {
        match seen.wakes.recv_timeout(MAX_PAUSE) {
            Ok(_) => {}
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => panic!("ADR-0071: the background work still runs"),
        }
    }
    let took = dropped.elapsed();
    assert!(
        took <= SLACK * 4,
        "ADR-0071: the background work ended {took:?} after the drop"
    );
}

/// A disk that is always full.
struct FullDisk(Sender<()>);

impl Store for FullDisk {
    fn save(&mut self, _: &Changes) -> Result<(), NotSaved> {
        let _ = self.0.send(());
        Err(NotSaved("full".to_owned()))
    }

    fn read(&mut self, _: &Place) -> Result<Option<Vec<u8>>, NotSaved> {
        Ok(None)
    }
}

#[test]
fn a_failed_save_is_tried_again_without_spinning() {
    let (saving, attempts) = channel();
    let (device, seen) = device(Box::new(FullDisk(saving)));
    device
        .act(|client, moment| client.invite("Ben", moment))
        .unwrap();
    assert!(device.problem().is_some());
    let _ = count(&attempts, MIN_PAUSE * 2);
    let during = Duration::from_secs(1);
    let tries = count(&attempts, during);
    let most = usize::try_from(during.as_millis() / MIN_PAUSE.as_millis()).unwrap() + 2;
    assert!(
        (2..=most).contains(&tries),
        "ADR-0071: a full disk was tried {tries} times in {during:?}, expected 2 to {most}"
    );
    assert_eq!(
        seen.sent.try_recv().ok(),
        None,
        "nothing is sent until it is saved"
    );
}

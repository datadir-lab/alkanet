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
/// How long a thread of a busy, shared test machine may wait for a core. Limits on the real clock measure the
/// machine as much as the driver, so they stay this loose. It is far below `MAX_PAUSE`, so a driver that waits for
/// its longest sleep instead of the moment of its work still fails. What the driver does is checked by the order of
/// its wake-ups and requests.
const BUSY: Duration = Duration::from_secs(5);

/// Something that the background work did, in the order it happened, at a time in milliseconds of the real clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Event {
    Woke(u64),
    Sent(u64),
}

/// What the background work of a device did, as seen from outside.
struct Seen {
    wakes: Receiver<Instant>,
    /// Wake-ups and requests together, in order.
    events: Receiver<Event>,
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
    let (happened, events) = channel();
    let sent_event = happened.clone();
    let (answering, answered) = channel();
    let device = Device::start_counted(
        client,
        Surroundings {
            random: Box::new(SystemRandom),
            store,
            routes: vec![Mode::Fast],
            connection: Box::new(move |request| {
                let at = milliseconds();
                let _ = sent_event.send(Event::Sent(at));
                let _ = sending.send(at);
                relay.answer(&request.bytes, 1)
            }),
            changed: Box::new(move || {
                let _ = answering.send(());
            }),
        },
        Box::new(move || {
            let _ = happened.send(Event::Woke(milliseconds()));
            let _ = woke.send(Instant::now());
        }),
    );
    let seen = Seen {
        wakes,
        events,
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
    assert!(
        sent >= next,
        "ADR-0071: a look left {} ms early",
        next - sent
    );
    // The wake-ups between the requests that were answered and this one. The first at or after the moment sends
    // it: the driver slept until then, and did not wait for a later wake-up or its longest sleep. There may be none,
    // when the driver woke just before the moment and its clock passed it before it looked for work.
    let mut requests = 0;
    let mut after_the_moment = 0;
    for event in seen.events.try_iter() {
        match event {
            Event::Sent(_) if requests == answered => break,
            Event::Sent(_) => requests += 1,
            Event::Woke(at) if requests == answered && at >= next => after_the_moment += 1,
            Event::Woke(_) => {}
        }
    }
    assert!(
        after_the_moment <= 1,
        "ADR-0071: the look left after {after_the_moment} wake-ups since its moment, not on the first"
    );
    let late = Duration::from_millis(sent - next);
    assert!(
        late <= BUSY,
        "ADR-0071: a look left {late:?} after its moment"
    );
}

#[test]
fn a_command_wakes_the_device_at_once() {
    let (device, seen) = device(Box::new(Nowhere::default()));
    let _ = count(&seen.wakes, MIN_PAUSE * 2);
    let next = device.act(|client, _| client.next_due(&[Mode::Fast]));
    assert_eq!(next, None, "ADR-0071: a new device has nothing to do");
    // Its next wake-up of its own is its longest sleep away, so a wake-up before that comes from the command.
    let _ = count(&seen.wakes, MIN_PAUSE * 2);
    let (commanded, commanded_at) = (Instant::now(), milliseconds());
    device
        .act(|client, moment| client.invite("Ben", moment))
        .unwrap();
    let woke = seen.wakes.recv_timeout(MAX_PAUSE).unwrap();
    let took = woke.saturating_duration_since(commanded);
    assert!(
        took <= BUSY,
        "ADR-0071: a command woke the device after {took:?}"
    );
    let sent = seen.sent.recv_timeout(MAX_PAUSE).unwrap();
    let took = Duration::from_millis(sent.saturating_sub(commanded_at));
    assert!(took <= BUSY, "ADR-0071: the first look left after {took:?}");
    // The first request comes on the wake-up of the command, with no sleep of its own between them. There is no
    // wake-up at all when the driver was still awake from before and saw the command before it slept (ADR-0071).
    let order: Vec<_> = seen.events.try_iter().collect();
    let first = order
        .iter()
        .position(|event| matches!(event, Event::Sent(_)));
    let woken = order[..first.unwrap()].iter().filter(|event| match event {
        Event::Woke(at) => *at >= commanded_at,
        Event::Sent(_) => false,
    });
    let woken = woken.count();
    assert!(
        woken <= 1,
        "ADR-0071: the first look left after {woken} wake-ups since the command, not on the first"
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
        took <= BUSY,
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

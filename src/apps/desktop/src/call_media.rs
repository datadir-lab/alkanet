// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The sound of a running call (ADR-0069). It joins the relay only through Tor, and the microphone is on only
//! while the call runs and its line exists. A call whose sound cannot flow ends, and the screen says why; the
//! other side learns only that it ended. A line that stops while the call runs also ends the call, with no
//! reason: the relay closes both legs when either side leaves, so a hang-up and a break look the same here.

use crate::Changed;
use crate::running::Hosted;
use alkanet_calls_core::CallId;
use alkanet_calls_line::{Microphone, Speaker};
use alkanet_crypto_core::{CALL_SECRET, Side};
use alkanet_messaging_ui::tr;
use alkanet_routes_tor::Tor;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;
use zeroize::Zeroize;

/// How often a flowing call is looked at, so that a stopped one ends soon.
const LOOK: Duration = Duration::from_millis(200);

/// What both sides need to meet, copied out of the client. Erased when dropped.
pub struct Meeting {
    pub(crate) id: CallId,
    pub(crate) side: Side,
    pub(crate) offer: [u8; CALL_SECRET],
    pub(crate) answer: [u8; CALL_SECRET],
    pub(crate) token: [u8; 32],
    pub(crate) relay: String,
}

impl Drop for Meeting {
    fn drop(&mut self) {
        self.offer.zeroize();
        self.answer.zeroize();
        self.token.zeroize();
    }
}

fn meeting(device: &Hosted) -> Option<Meeting> {
    device.act(|client, _| {
        let relay = client.meeting_relay()?.to_owned();
        let running = client.running_call()?;
        Some(Meeting {
            id: running.id,
            side: running.side,
            offer: running.offer,
            answer: running.answer,
            token: running.token,
            relay,
        })
    })
}

/// Why a call ended by itself. Only this screen learns it: not the log, not the relay, not the other side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    /// Joining the relay through Tor failed.
    Relay,
    /// The microphone or the loudspeaker did not start.
    Sound,
}

impl Ended {
    #[must_use]
    pub fn text(self) -> String {
        match self {
            Self::Relay => tr!("call.ended-relay"),
            Self::Sound => tr!("call.ended-sound"),
        }
        .to_owned()
    }
}

/// The microphone and the loudspeaker of a call. The microphone is on while this exists.
pub struct Sound {
    pub microphone: Box<dyn Microphone>,
    pub speaker: Box<dyn Speaker>,
}

/// A call whose sound flows. Dropping it stops the sound.
pub trait Flowing: Send {
    /// Whether the sound still flows. It stops when the other side leaves or the connection breaks.
    fn is_running(&self) -> bool;
}

/// How the sound of a call flows: through Tor to the relay in the app, pretended in tests.
pub trait CallWay {
    /// Starts the microphone and the loudspeaker, or neither.
    fn sound(&self) -> Option<Sound>;

    /// What joins the other side, on a thread of its own.
    fn joiner(&self) -> Arc<dyn Join>;
}

/// Joins the other side of a call.
pub trait Join: Send + Sync {
    /// Joins the other side and lets the sound flow. This may wait minutes for the other side.
    fn join(&self, tor: &Tor, meeting: &Meeting, sound: Sound) -> Option<Box<dyn Flowing>>;
}

/// How the sound of a call ended.
#[derive(Clone, Copy)]
enum Over {
    Because(Ended),
    /// The line stopped: the other side left, or the connection broke. Nobody can tell which.
    Stopped,
}

enum Flow {
    Joining,
    Flowing(Box<dyn Flowing>),
    Ended(Ended),
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The sound of one running call.
struct Media {
    id: CallId,
    stopped: Arc<AtomicBool>,
    flow: Arc<Mutex<Flow>>,
}

impl Media {
    fn start(sound: &CallSound, meeting: Meeting) -> Self {
        let (id, stopped) = (meeting.id, Arc::new(AtomicBool::new(false)));
        // The call was accepted: from now on the microphone is on, and the screen says so.
        let Some(heard) = sound.way.sound() else {
            let flow = Arc::new(Mutex::new(Flow::Ended(Ended::Sound)));
            return Self { id, stopped, flow };
        };
        let flow = Arc::new(Mutex::new(Flow::Joining));
        let (way, tor) = (sound.way.joiner(), Arc::clone(&sound.tor));
        let (changed, is_stopped, slot) = (
            Arc::clone(&sound.changed),
            Arc::clone(&stopped),
            Arc::clone(&flow),
        );
        thread::spawn(move || {
            let joined = way.join(&tor, &meeting, heard);
            let mut flow = lock(&slot);
            if is_stopped.load(Ordering::SeqCst) {
                return;
            }
            *flow = joined.map_or(Flow::Ended(Ended::Relay), Flow::Flowing);
            drop(flow);
            changed();
            watch(&slot, &is_stopped, &changed);
        });
        Self { id, stopped, flow }
    }

    /// Whether the sound does not flow, and why, if the screen may say it.
    fn ended(&self) -> Option<Over> {
        match &*lock(&self.flow) {
            Flow::Joining => None,
            Flow::Flowing(line) => (!line.is_running()).then_some(Over::Stopped),
            Flow::Ended(why) => Some(Over::Because(*why)),
        }
    }
}

/// Tells the screen when a flowing line stops by itself.
fn watch(flow: &Mutex<Flow>, stopped: &AtomicBool, changed: &Changed) {
    loop {
        thread::sleep(LOOK);
        if stopped.load(Ordering::SeqCst) {
            return;
        }
        if !matches!(&*lock(flow), Flow::Flowing(line) if line.is_running()) {
            changed();
            return;
        }
    }
}

impl Drop for Media {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::SeqCst);
        let flow = std::mem::replace(&mut *lock(&self.flow), Flow::Joining);
        drop(flow);
    }
}

/// The sound of the one call of this device.
pub(crate) struct CallSound {
    tor: Arc<Tor>,
    way: Rc<dyn CallWay>,
    changed: Changed,
    media: Mutex<Option<Media>>,
    ended: Mutex<Option<Ended>>,
}

impl CallSound {
    pub fn new(tor: Arc<Tor>, way: Rc<dyn CallWay>, changed: Changed) -> Self {
        let (media, ended) = (Mutex::new(None), Mutex::new(None));
        Self {
            tor,
            way,
            changed,
            media,
            ended,
        }
    }

    /// Starts the sound of a call that runs, and stops it when the call is over. A call whose sound cannot flow,
    /// or whose line stopped, is hung up, which tells the other side as any hang-up does.
    pub fn follow(&self, private: &Hosted, public: Option<&Hosted>) {
        let running = meeting(private).map(|it| (it, private));
        let running =
            running.or_else(|| public.and_then(|device| Some((meeting(device)?, device))));
        let mut media = lock(&self.media);
        let Some((meeting, device)) = running else {
            *media = None;
            return;
        };
        let id = meeting.id;
        if media.as_ref().is_none_or(|media| media.id != id) {
            *media = None;
            *media = Some(Media::start(self, meeting));
        }
        let Some(why) = media.as_ref().and_then(Media::ended) else {
            return;
        };
        // Hanging up tells the screens, which look at the sound again: the lock is let go first.
        *media = None;
        drop(media);
        device.act(|client, moment| {
            if client.running_call().is_some_and(|call| call.id == id) {
                let _ = client.hang_up(moment);
            }
        });
        if let Over::Because(why) = why {
            *lock(&self.ended) = Some(why);
        }
    }

    /// Why the last call ended by itself, once.
    pub fn ended(&self) -> Option<Ended> {
        lock(&self.ended).take()
    }
}

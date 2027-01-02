// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A pretended way for the sound of calls: it can fail to start the sound, fail to join, or break midway. As the
//! real relay does, it closes both lines of a call when either one leaves or breaks.

use alkanet_calls_line::{Microphone, Speaker};
use alkanet_desktop::{CallWay, Flowing, Join, Meeting, Sound};
use alkanet_routes_tor::Tor;
use alkanet_voice_core::BLOCK_SAMPLES;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

/// What the next call meets. By default, its sound flows until it is hung up.
#[derive(Default)]
struct Plan {
    no_sound: AtomicBool,
    no_relay: AtomicBool,
    joins: AtomicUsize,
    /// Whether the line of the last call still runs.
    line: Mutex<Option<Arc<AtomicBool>>>,
    relay: Mutex<Arc<Relay>>,
}

/// The lines that meet at one relay.
#[derive(Default)]
struct Relay(Mutex<Vec<Arc<AtomicBool>>>);

impl Relay {
    /// Closes every line, as the relay closes both legs when one leaves.
    fn close(&self) {
        for line in self.0.lock().unwrap_or_else(PoisonError::into_inner).iter() {
            line.store(false, Ordering::SeqCst);
        }
    }
}

fn relay(plan: &Plan) -> Arc<Relay> {
    Arc::clone(&plan.relay.lock().unwrap_or_else(PoisonError::into_inner))
}

#[derive(Clone, Default)]
pub struct CallLine(Arc<Plan>);

impl CallLine {
    /// The microphone or the loudspeaker will not start.
    pub fn without_sound(&self) {
        self.0.no_sound.store(true, Ordering::SeqCst);
    }

    /// The relay will not be reached.
    pub fn without_relay(&self) {
        self.0.no_relay.store(true, Ordering::SeqCst);
    }

    /// How often a call joined, or tried to.
    pub fn joins(&self) -> usize {
        self.0.joins.load(Ordering::SeqCst)
    }

    /// Whether a line runs now.
    pub fn is_flowing(&self) -> bool {
        let line = self.0.line.lock().unwrap_or_else(PoisonError::into_inner);
        line.as_ref().is_some_and(|it| it.load(Ordering::SeqCst))
    }

    /// The other side's calls meet ours at the same relay.
    pub fn meet(&self, other: &Self) {
        *other.0.relay.lock().unwrap_or_else(PoisonError::into_inner) = relay(&self.0);
    }

    /// The connection breaks, and the relay closes both lines.
    pub fn break_line(&self) {
        relay(&self.0).close();
    }
}

struct Silence;

impl Microphone for Silence {
    fn take(&mut self, _: &mut [i16; BLOCK_SAMPLES]) -> usize {
        0
    }
}

impl Speaker for Silence {
    fn play(&mut self, _: &[i16; BLOCK_SAMPLES]) {}
}

/// Stops running when it is dropped, as a real line does.
struct Line {
    running: Arc<AtomicBool>,
    relay: Arc<Relay>,
    _sound: Sound,
}

impl Flowing for Line {
    fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }
}

impl Drop for Line {
    fn drop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        self.relay.close();
    }
}

impl CallWay for CallLine {
    fn sound(&self) -> Option<Sound> {
        (!self.0.no_sound.load(Ordering::SeqCst)).then(|| Sound {
            microphone: Box::new(Silence),
            speaker: Box::new(Silence),
        })
    }

    fn joiner(&self) -> Arc<dyn Join> {
        Arc::new(self.clone())
    }
}

impl Join for CallLine {
    fn join(&self, _: &Tor, _: &Meeting, sound: Sound) -> Option<Box<dyn Flowing>> {
        self.0.joins.fetch_add(1, Ordering::SeqCst);
        if self.0.no_relay.load(Ordering::SeqCst) {
            return None;
        }
        let running = Arc::new(AtomicBool::new(true));
        *self.0.line.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::clone(&running));
        let relay = relay(&self.0);
        relay
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Arc::clone(&running));
        Some(Box::new(Line {
            running,
            relay,
            _sound: sound,
        }))
    }
}

// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A pretended way for the sound of calls: it can fail to start the sound, fail to join, or break midway.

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

    /// The connection of the running line breaks.
    pub fn break_line(&self) {
        let line = self.0.line.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(running) = line.as_ref() {
            running.store(false, Ordering::SeqCst);
        }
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
        Some(Box::new(Line {
            running,
            _sound: sound,
        }))
    }
}

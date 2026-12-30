// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What recordings look like. They are read and decoded in the background, so that the screen never waits for the
//! disk (ADR-0054).

use crate::Changed;
use crate::opening::Source;
use alkanet_envelope_core::EventId;
use alkanet_messaging_ui::{ChatId, LINES, Line};
use alkanet_voice_core::{RATE, decode, levels};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

type Key = (ChatId, EventId);

enum Known {
    Soon,
    /// `None` if it cannot be played.
    Ready(Option<Line>),
}

/// Kept, because decoding them for every picture of the screen is slow.
pub struct Lines {
    known: Arc<Mutex<Vec<(Key, Known)>>>,
    tasks: Sender<(Key, Source)>,
}

fn open(known: &Mutex<Vec<(Key, Known)>>) -> MutexGuard<'_, Vec<(Key, Known)>> {
    known.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Lines {
    pub fn start(changed: Changed) -> Self {
        let known = Arc::new(Mutex::new(Vec::new()));
        let (tasks, todo) = channel::<(Key, Source)>();
        let used = Arc::clone(&known);
        thread::spawn(move || {
            for (key, source) in todo {
                let line = line(source());
                let mut known = open(&used);
                if let Some((_, place)) = known.iter_mut().find(|(other, _)| *other == key) {
                    *place = Known::Ready(line);
                }
                drop(known);
                changed();
            }
        });
        Self { known, tasks }
    }

    /// The line of a recording, or `None` while it is read, or if it cannot be played. `source` is asked only the
    /// first time.
    pub fn get(&self, key: Key, source: impl FnOnce() -> Option<Source>) -> Option<Line> {
        let mut known = open(&self.known);
        if let Some((_, found)) = known.iter().find(|(other, _)| *other == key) {
            return match found {
                Known::Soon => None,
                Known::Ready(line) => line.clone(),
            };
        }
        if let Some(source) = source() {
            let shape = match self.tasks.send((key, source)) {
                Ok(()) => Known::Soon,
                Err(_) => Known::Ready(None),
            };
            known.push((key, shape));
        }
        None
    }

    pub fn retain(&self, keep: impl Fn(Key) -> bool) {
        open(&self.known).retain(|(key, _)| keep(*key));
    }
}

fn line(bytes: Option<Vec<u8>>) -> Option<Line> {
    let samples = decode(&bytes?)?;
    Some(Line {
        seconds: samples.len() / RATE,
        levels: levels(&samples, LINES),
    })
}

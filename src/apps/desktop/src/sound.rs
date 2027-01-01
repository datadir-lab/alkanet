// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The microphone and the loudspeaker of this device.

use crate::Changed;
use alkanet_calls_line::{Microphone as Listening, Speaker as Playing};
use alkanet_messaging_ui::{Speed, tr};
use alkanet_voice_core::BLOCK_SAMPLES;
use alkanet_voice_core::{MAX_SECONDS, RATE};
use rune::{
    AudioClip, AudioClipPlayer, AudioInputConfig, AudioInputError, AudioInputStream, AudioOutput,
    AudioOutputError, AudioOutputSpec, AudioOutputState, SampleFormat,
};
use std::collections::VecDeque;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

const LONGEST: usize = MAX_SECONDS * RATE;
/// A tenth of a second. The screen shows the loudness of each.
const MOMENT: usize = RATE / 10;
const TICK: Duration = Duration::from_millis(100);

type Microphone = dyn Fn(AudioInputConfig) -> Result<AudioInputStream, AudioInputError>;
type Speaker = dyn Fn(AudioClip) -> Result<AudioClipPlayer, AudioOutputError>;

/// How to reach the sound of this device. Tests have no microphone.
#[derive(Clone)]
pub struct Sounds {
    pub microphone: Arc<Microphone>,
    pub speaker: Arc<Speaker>,
}

impl Sounds {
    #[must_use]
    pub fn of_this_device() -> Self {
        Self {
            microphone: Arc::new(AudioInputStream::open),
            speaker: Arc::new(AudioClipPlayer::open),
        }
    }
}

fn rate() -> u32 {
    u32::try_from(RATE).unwrap_or(u32::MAX)
}

/// One recording, only in memory.
pub(crate) struct Take {
    said: Arc<Mutex<Vec<i16>>>,
    /// The microphone is on while this exists.
    stream: Option<AudioInputStream>,
}

fn open(said: &Mutex<Vec<i16>>) -> MutexGuard<'_, Vec<i16>> {
    said.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Take {
    pub fn start(sounds: &Sounds, changed: &Changed) -> Result<Self, String> {
        let said = Arc::new(Mutex::new(Vec::new()));
        let (more, changed) = (Arc::clone(&said), Arc::clone(changed));
        let config = AudioInputConfig::new(rate(), 1).on_samples(move |heard| {
            let mut said = open(&more);
            let before = said.len();
            let room = LONGEST - before;
            said.extend(heard.iter().take(room).copied().map(whole));
            let is_moment = said.len() / MOMENT != before / MOMENT;
            drop(said);
            if is_moment {
                changed();
            }
        });
        let stream = (sounds.microphone)(config).map_err(|error| match error {
            AudioInputError::PermissionDenied(_) => tr!("voice.not-allowed").to_owned(),
            _ => tr!("voice.no-microphone").to_owned(),
        })?;
        let stream = Some(stream);
        Ok(Self { said, stream })
    }

    pub fn stop(&mut self) {
        if let Some(stream) = self.stream.take() {
            stream.stop();
        }
    }

    /// It ends by itself when the recording is full, or the microphone is gone.
    pub fn is_recording(&self) -> bool {
        let stream = self.stream.as_ref();
        stream.is_some_and(AudioInputStream::is_running) && self.length() < LONGEST
    }

    pub fn length(&self) -> usize {
        open(&self.said).len()
    }

    pub fn samples(&self) -> Vec<i16> {
        open(&self.said).clone()
    }

    /// How loud the last moments were, from 0 to 100. The newest is last.
    pub fn moments(&self, count: usize) -> Vec<u8> {
        let said = open(&self.said);
        let whole = said.len() / MOMENT;
        let first = whole.saturating_sub(count) * MOMENT;
        let moments = said[first..whole * MOMENT].chunks(MOMENT);
        let loudest = |part: &[i16]| {
            let sizes = part.iter().map(|sample| sample.unsigned_abs());
            // Speech is rarely louder than a third of what is possible.
            u8::try_from(sizes.max().unwrap_or(0) / 100).map_or(100, |level| level.min(100))
        };
        moments.map(loudest).collect()
    }
}

impl Drop for Take {
    fn drop(&mut self) {
        self.stop();
    }
}

/// A sample between -1 and 1 as a whole number.
fn whole(sample: f32) -> i16 {
    /// Added to a small number, it leaves the whole part in the lowest bits.
    const SHIFT: f32 = 12_582_912.0;
    let sample = if sample.is_finite() { sample } else { 0.0 };
    let bits = sample.clamp(-1.0, 1.0).mul_add(32_767.0, SHIFT).to_bits();
    let [low, high, ..] = bits.to_le_bytes();
    i16::from_le_bytes([low, high])
}

/// Something that is played or paused.
pub(crate) struct Heard {
    player: AudioClipPlayer,
    /// The screen is drawn again and again while this exists.
    ticks: Option<Sender<()>>,
}

impl Heard {
    pub fn start(
        sounds: &Sounds,
        samples: &[i16],
        speed: Speed,
        changed: &Changed,
    ) -> Result<Self, String> {
        let failed = || tr!("voice.no-speaker").to_owned();
        let clip = AudioClip::from_pcm_i16(rate(), 1, samples).map_err(|_| failed())?;
        let player = (sounds.speaker)(clip).map_err(|_| failed())?;
        let ticks = None;
        let mut heard = Self { player, ticks };
        heard.set_speed(speed);
        heard.toggle(changed);
        Ok(heard)
    }

    pub fn toggle(&mut self, changed: &Changed) {
        if self.is_running() {
            self.player.pause();
            self.ticks = None;
        } else {
            self.player.play();
            self.ticks = Some(tick(Arc::clone(changed)));
        }
    }

    pub fn set_speed(&self, speed: Speed) {
        self.player.set_rate(speed.factor());
    }

    pub fn is_running(&self) -> bool {
        let state = self.player.state();
        matches!(
            state,
            AudioOutputState::Playing | AudioOutputState::Draining
        )
    }

    pub fn is_over(&self) -> bool {
        !self.is_running() && !matches!(self.player.state(), AudioOutputState::Paused)
    }

    pub fn percent(&self) -> u8 {
        let all = self.player.total_frames().max(1);
        u8::try_from(self.player.frame_position() * 100 / all).map_or(100, |part| part.min(100))
    }
}

/// Ends when the other side is dropped.
fn tick(changed: Changed) -> Sender<()> {
    let (sender, end) = channel();
    thread::spawn(move || {
        while end.recv_timeout(TICK) == Err(RecvTimeoutError::Timeout) {
            changed();
        }
    });
    sender
}

/// At most half a second waits for the call, so that a slow moment does not delay all the rest.
const CALL_QUEUE: usize = RATE / 2;

/// The microphone during an accepted call (ADR-0062). It is on while this exists.
pub(crate) struct CallMicrophone {
    heard: Arc<Mutex<VecDeque<i16>>>,
    stream: AudioInputStream,
}

impl CallMicrophone {
    pub fn start(sounds: &Sounds) -> Result<Self, String> {
        let heard = Arc::new(Mutex::new(VecDeque::new()));
        let more = Arc::clone(&heard);
        let config = AudioInputConfig::new(rate(), 1).on_samples(move |samples| {
            let mut heard = more.lock().unwrap_or_else(PoisonError::into_inner);
            heard.extend(samples.iter().copied().map(whole));
            let extra = heard.len().saturating_sub(CALL_QUEUE);
            heard.drain(..extra);
        });
        let stream = (sounds.microphone)(config).map_err(|error| match error {
            AudioInputError::PermissionDenied(_) => tr!("voice.not-allowed").to_owned(),
            _ => tr!("voice.no-microphone").to_owned(),
        })?;
        Ok(Self { heard, stream })
    }
}

impl Listening for CallMicrophone {
    fn take(&mut self, samples: &mut [i16; BLOCK_SAMPLES]) -> usize {
        let mut heard = self.heard.lock().unwrap_or_else(PoisonError::into_inner);
        let count = heard.len().min(BLOCK_SAMPLES);
        for (sample, said) in samples.iter_mut().zip(heard.drain(..count)) {
            *sample = said;
        }
        count
    }
}

impl Drop for CallMicrophone {
    fn drop(&mut self) {
        self.stream.stop();
    }
}

/// The loudspeaker during a call.
pub(crate) struct CallSpeaker(AudioOutput);

impl CallSpeaker {
    pub fn start() -> Result<Self, String> {
        let spec = AudioOutputSpec::new(SampleFormat::I16, rate(), 1);
        let output = AudioOutput::open(spec).map_err(|_| tr!("voice.no-speaker").to_owned())?;
        output.play();
        Ok(Self(output))
    }
}

impl Playing for CallSpeaker {
    fn play(&mut self, samples: &[i16; BLOCK_SAMPLES]) {
        // A full buffer means that we are behind: this block is skipped.
        let _ = self.0.push_i16(samples);
    }
}

#[cfg(test)]
mod tests {
    use super::whole;

    #[test]
    fn samples_become_whole_numbers() {
        let pairs = [
            (0.0, 0),
            (1.0, 32_767),
            (-1.0, -32_767),
            (0.5, 16_384),
            (-0.25, -8_192),
            (7.0, 32_767),
            (f32::NAN, 0),
            (f32::NEG_INFINITY, 0),
        ];
        for (sample, expected) in pairs {
            assert_eq!(whole(sample), expected, "{sample}");
        }
    }
}

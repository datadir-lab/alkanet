// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Records and plays voice messages. Nothing of a recording is on the disk before it is sent. See ADR-0042.

use crate::Changed;
use crate::running::Running;
use crate::sound::{Heard, Sounds, Take};
use alkanet_envelope_core::{EventId, Media};
use alkanet_messaging_core::Message;
use alkanet_messaging_ui::{
    ChatId, DRAFT_LINES, Draft, LINES, Line, Playing, Sound, Speed, Voice, tr,
};
use alkanet_voice_core::{RATE, decode, encode, levels};
use std::sync::{Mutex, PoisonError};

pub struct Voices {
    sounds: Sounds,
    changed: Changed,
    take: Option<(ChatId, Take)>,
    heard: Option<(Sound, Heard)>,
    speed: Speed,
    /// What recordings look like, because decoding them for every picture of the screen is slow.
    lines: Mutex<Vec<(ChatId, EventId, Option<Line>)>>,
}

impl Voices {
    pub const fn new(sounds: Sounds, changed: Changed) -> Self {
        Self {
            sounds,
            changed,
            take: None,
            heard: None,
            speed: Speed::Normal,
            lines: Mutex::new(Vec::new()),
        }
    }

    /// Nothing stays of a message that is gone, whoever deleted it. It also stops playing.
    pub fn keep(&mut self, is_there: impl Fn(ChatId, EventId) -> bool) {
        self.heard.take_if(|(sound, _)| match sound {
            Sound::Sent(chat, message) => !is_there(*chat, *message),
            Sound::Draft => false,
        });
        let lines = self.lines.get_mut();
        let lines = lines.unwrap_or_else(PoisonError::into_inner);
        lines.retain(|(chat, message, _)| is_there(*chat, *message));
    }

    /// Nothing of a deleted chat stays.
    pub fn forget(&mut self, chat: ChatId) {
        self.take.take_if(|(to, _)| *to == chat);
        self.heard.take_if(|(sound, _)| match sound {
            Sound::Draft => self.take.is_none(),
            Sound::Sent(of, _) => *of == chat,
        });
        let lines = self.lines.get_mut();
        let lines = lines.unwrap_or_else(PoisonError::into_inner);
        lines.retain(|(of, _, _)| *of != chat);
    }
}

/// A recording is small, so it is read when it is needed (ADR-0057).
fn samples(running: &Running, chat: ChatId, message: &Message) -> Option<Vec<i16>> {
    let attachment = message.attachment.as_ref()?;
    let is_voice = attachment.media() == Media::Voice && attachment.is_whole();
    decode(&is_voice.then(|| running.source(chat, message))??()?)
}

impl Voice for Running {
    fn record(&mut self, to: ChatId) -> Result<(), String> {
        let voices = &mut self.voices;
        if voices.take.is_some() {
            return Err(tr!("voice.other-draft").to_owned());
        }
        // Otherwise it would be part of the recording.
        voices.heard = None;
        let take = Take::start(&voices.sounds, &voices.changed)?;
        voices.take = Some((to, take));
        Ok(())
    }

    fn stop_recording(&mut self) {
        if let Some((_, take)) = &mut self.voices.take {
            take.stop();
        }
    }

    fn discard(&mut self) {
        self.voices.take = None;
        self.voices
            .heard
            .take_if(|(sound, _)| *sound == Sound::Draft);
    }

    fn draft(&self) -> Option<Draft> {
        let (to, take) = self.voices.take.as_ref()?;
        let is_recording = take.is_recording();
        Some(Draft {
            to: *to,
            seconds: take.length() / RATE,
            levels: if is_recording {
                take.moments(DRAFT_LINES)
            } else {
                levels(&take.samples(), DRAFT_LINES)
            },
            is_recording,
        })
    }

    fn send_recording(&mut self, is_once: bool) -> Result<(), String> {
        self.stop_recording();
        let take = self.voices.take.as_ref();
        let recording = take.and_then(|(to, take)| Some((*to, encode(&take.samples())?)));
        let Some((to, recording)) = recording else {
            self.discard();
            return Err(tr!("voice.empty").to_owned());
        };
        self.send_attachment(to, (Media::Voice, &recording), is_once)?;
        self.discard();
        Ok(())
    }

    fn line(&self, chat: ChatId, message: &Message) -> Option<Line> {
        let lines = self.voices.lines.lock();
        let mut lines = lines.unwrap_or_else(PoisonError::into_inner);
        let mut known = lines.iter();
        if let Some((_, _, line)) = known.find(|(of, id, _)| (*of, *id) == (chat, message.id)) {
            return line.clone();
        }
        let line = samples(self, chat, message).map(|samples| Line {
            seconds: samples.len() / RATE,
            levels: levels(&samples, LINES),
        });
        lines.push((chat, message.id, line.clone()));
        line
    }

    fn play(&mut self, message: Option<(ChatId, &Message)>) -> Result<(), String> {
        let sound = message.map_or(Sound::Draft, |(chat, message)| {
            Sound::Sent(chat, message.id)
        });
        // Our own voice in the loudspeaker would be recorded again.
        self.stop_recording();
        let voices = &mut self.voices;
        if let Some((_, heard)) = voices.heard.as_mut().filter(|(now, _)| *now == sound) {
            heard.toggle(&voices.changed);
            return Ok(());
        }
        let samples = match message {
            Some((chat, message)) => samples(self, chat, message),
            None => self.voices.take.as_ref().map(|(_, take)| take.samples()),
        };
        let samples = samples.ok_or_else(|| tr!("voice.never").to_owned())?;
        let voices = &mut self.voices;
        voices.heard = None;
        let heard = Heard::start(&voices.sounds, &samples, voices.speed, &voices.changed)?;
        voices.heard = Some((sound, heard));
        Ok(())
    }

    fn playing(&self) -> Option<Playing> {
        let (sound, heard) = self.voices.heard.as_ref()?;
        (!heard.is_over()).then(|| Playing {
            sound: *sound,
            percent: heard.percent(),
            is_running: heard.is_running(),
            speed: self.voices.speed,
        })
    }

    fn set_speed(&mut self, speed: Speed) {
        self.voices.speed = speed;
        if let Some((_, heard)) = &self.voices.heard {
            heard.set_speed(speed);
        }
    }
}

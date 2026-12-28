// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Voice messages that nobody recorded.

use crate::pretended::{Pretended, chat_id};
use alkanet_envelope_core::EventId;
use alkanet_messaging_core::Message;
use alkanet_messaging_ui::{ChatId, DRAFT_LINES, Draft, LINES, Line, Playing, Sound, Speed, Voice};

/// Words with pauses between them.
fn levels(count: usize) -> Vec<u8> {
    let level = |at: usize| [12, 48, 90, 64, 100, 38, 8, 5, 30, 72, 55][at * 7 % 11];
    (0..count).map(level).collect()
}

impl Pretended {
    /// While recording, a message is not heard, and otherwise one is.
    pub fn with_voice(is_recording: bool) -> Self {
        let to = chat_id(1);
        let heard = Sound::Sent(to, EventId([4; 16]));
        Self {
            recording: Some(Draft {
                to,
                seconds: 7,
                levels: levels(DRAFT_LINES),
                is_recording,
            }),
            playing: (!is_recording).then_some(Playing {
                sound: heard,
                percent: 40,
                is_running: true,
                speed: Speed::Faster,
            }),
            ..Self::default()
        }
    }
}

impl Voice for Pretended {
    fn record(&mut self, to: ChatId) -> Result<(), String> {
        self.recording = Some(Draft {
            to,
            seconds: 7,
            levels: levels(DRAFT_LINES),
            is_recording: true,
        });
        Ok(())
    }

    fn stop_recording(&mut self) {
        if let Some(draft) = &mut self.recording {
            draft.is_recording = false;
        }
    }

    fn discard(&mut self) {
        self.recording = None;
    }

    fn draft(&self) -> Option<Draft> {
        self.recording.clone()
    }

    fn send_recording(&mut self, _: bool) -> Result<(), String> {
        self.recording = None;
        Ok(())
    }

    fn line(&self, _: ChatId, _: &Message) -> Option<Line> {
        let seconds = 23;
        let levels = levels(LINES);
        Some(Line { seconds, levels })
    }

    fn play(&mut self, message: Option<(ChatId, &Message)>) -> Result<(), String> {
        self.playing = Some(Playing {
            sound: message.map_or(Sound::Draft, |(chat, message)| {
                Sound::Sent(chat, message.id)
            }),
            percent: 40,
            is_running: true,
            speed: Speed::Faster,
        });
        Ok(())
    }

    fn playing(&self) -> Option<Playing> {
        self.playing
    }

    fn set_speed(&mut self, speed: Speed) {
        if let Some(playing) = &mut self.playing {
            playing.speed = speed;
        }
    }
}

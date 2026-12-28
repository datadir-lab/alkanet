// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What the screens need to record and play voice messages. See ADR-0042.

use crate::chat_id::ChatId;
use alkanet_envelope_core::EventId;
use alkanet_messaging_core::Message;

/// How many lines show the loudness of a recording.
pub const LINES: usize = 32;
/// The same for a draft, which has to fit between the buttons of the smallest window.
pub const DRAFT_LINES: usize = 24;

/// The recording that was not sent yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draft {
    pub to: ChatId,
    pub seconds: usize,
    /// From 0 to 100. While recording, the last moments.
    pub levels: Vec<u8>,
    /// Whether the microphone is on.
    pub is_recording: bool,
}

/// What can be played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    Draft,
    Sent(ChatId, EventId),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Speed {
    #[default]
    Normal,
    Faster,
    Double,
}

impl Speed {
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Normal => Self::Faster,
            Self::Faster => Self::Double,
            Self::Double => Self::Normal,
        }
    }

    #[must_use]
    pub const fn factor(self) -> f32 {
        match self {
            Self::Normal => 1.0,
            Self::Faster => 1.5,
            Self::Double => 2.0,
        }
    }

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Normal => "1×",
            Self::Faster => "1.5×",
            Self::Double => "2×",
        }
    }
}

/// What is played now, or paused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Playing {
    pub sound: Sound,
    /// How much was heard, from 0 to 100.
    pub percent: u8,
    pub is_running: bool,
    pub speed: Speed,
}

/// What a recording looks like.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub seconds: usize,
    pub levels: Vec<u8>,
}

/// The microphone and the loudspeaker.
pub trait Voice {
    /// Turns the microphone on.
    ///
    /// # Errors
    /// If there is none, it is not allowed, or another recording waits.
    fn record(&mut self, to: ChatId) -> Result<(), String>;

    /// Turns the microphone off, and keeps what was said.
    fn stop_recording(&mut self);

    /// Turns the microphone off, and forgets what was said.
    fn discard(&mut self);

    fn draft(&self) -> Option<Draft>;

    /// Sends the recording to the chat that it was made for, perhaps so that it can be opened once.
    ///
    /// # Errors
    /// If nothing was recorded, or the contact is unknown or blocked.
    fn send_recording(&mut self, is_once: bool) -> Result<(), String>;

    /// `None` if this is no recording that can be played.
    fn line(&self, chat: ChatId, message: &Message) -> Option<Line>;

    /// Plays the draft or a message, or pauses it if it is playing.
    ///
    /// # Errors
    /// If there is no loudspeaker, or this cannot be played.
    fn play(&mut self, message: Option<(ChatId, &Message)>) -> Result<(), String>;

    fn playing(&self) -> Option<Playing>;

    fn set_speed(&mut self, speed: Speed);
}

// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! How the app protects this device while nobody uses it. Nobody is told. See ADR-0049.

use crate::client::Client;
use crate::records::Part;
use alkanet_crypto_core::Sessions;
use alkanet_envelope_core::FormatError;

/// After how long without use the app locks. The numbers are saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pause {
    Short = 1,
    Hour = 2,
}

impl Pause {
    #[must_use]
    pub const fn seconds(self) -> u64 {
        match self {
            Self::Short => 5 * 60,
            Self::Hour => 60 * 60,
        }
    }
}

const HIDDEN: u8 = 16;
/// Set when screenshots may show the window. Older saved choices lack it, so they keep the window out (ADR-0065).
const SHOWN_TO_CAPTURE: u8 = 32;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Habits {
    /// `None` if the app locks only when it is told to.
    pub pause: Option<Pause>,
    /// Whether the list of chats leaves out what was written.
    pub hides_messages: bool,
    /// Whether screenshots, recordings and screen sharing may show the window. At first they may not.
    pub allows_capture: bool,
}

impl Habits {
    pub(crate) fn number(self) -> u8 {
        let pause = self.pause.map_or(0, |pause| pause as u8);
        let hidden = if self.hides_messages { HIDDEN } else { 0 };
        let shown = if self.allows_capture {
            SHOWN_TO_CAPTURE
        } else {
            0
        };
        pause | hidden | shown
    }

    pub(crate) const fn from_number(number: u8) -> Result<Self, FormatError> {
        let pause = match number & !(HIDDEN | SHOWN_TO_CAPTURE) {
            0 => None,
            1 => Some(Pause::Short),
            2 => Some(Pause::Hour),
            _ => return Err(FormatError::Invalid),
        };
        Ok(Self {
            pause,
            hides_messages: number & HIDDEN != 0,
            allows_capture: number & SHOWN_TO_CAPTURE != 0,
        })
    }
}

impl<S: Sessions> Client<S> {
    pub const fn habits(&self) -> Habits {
        self.habits
    }

    pub fn set_habits(&mut self, habits: Habits) {
        self.habits = habits;
        self.unsaved.mark(Part::Profile);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_choice_is_saved_and_read_back() {
        for pause in [None, Some(Pause::Short), Some(Pause::Hour)] {
            for hides_messages in [false, true] {
                for allows_capture in [false, true] {
                    let habits = Habits {
                        pause,
                        hides_messages,
                        allows_capture,
                    };
                    assert_eq!(Habits::from_number(habits.number()), Ok(habits));
                }
            }
        }
    }

    /// Choices saved before the switch existed keep the window out of screenshots.
    #[test]
    fn older_choices_keep_the_window_out_of_screenshots() {
        for number in [0, 1, 2, HIDDEN, HIDDEN | 1, HIDDEN | 2] {
            let habits = Habits::from_number(number).expect("an older choice");
            assert!(!habits.allows_capture, "{number}");
        }
        assert!(!Habits::default().allows_capture);
    }

    #[test]
    fn unknown_choices_are_refused() {
        assert_eq!(Habits::from_number(64), Err(FormatError::Invalid));
        assert_eq!(Habits::from_number(3), Err(FormatError::Invalid));
    }
}

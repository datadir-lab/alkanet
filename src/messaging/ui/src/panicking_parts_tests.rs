// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The rest of the backend that fails a test as soon as anything asks it for something, except for the time.

use super::panicking::Panicking;
use crate::backend::Refusal;
use crate::changing::{Change, Changing};
use crate::chat_id::ChatId;
use crate::keychain::{SystemUnlock, Unlocking};
use crate::locking::Locking;
use crate::opening::Opening;
use crate::sound::{Draft, Line, Playing, Speed, Voice};
use alkanet_messaging_core::{Habits, Message};

impl Changing for Panicking {
    fn change_passphrase(&mut self, _: &str, _: &str) {
        unreachable!("the practice used the backend")
    }

    fn change(&self) -> Option<Change> {
        unreachable!("the practice used the backend")
    }

    fn forget_change(&mut self) {
        unreachable!("the practice used the backend")
    }
}

impl Locking for Panicking {
    fn habits(&self) -> Habits {
        unreachable!("the practice used the backend")
    }

    fn set_habits(&mut self, _: Habits) {
        unreachable!("the practice used the backend")
    }

    /// The clock for locking after a pause, which every press reads. It saves and sends nothing.
    fn seconds(&self) -> u64 {
        0
    }
}

impl Opening for Panicking {
    fn open_once(&mut self, _: ChatId, _: &Message) -> Result<(), String> {
        unreachable!("the practice used the backend")
    }

    fn opened(&self) -> Option<(ChatId, &Message)> {
        unreachable!("the practice used the backend")
    }

    fn close_once(&mut self) {
        unreachable!("the practice used the backend")
    }
}

impl Voice for Panicking {
    fn record(&mut self, _: ChatId) -> Result<(), String> {
        unreachable!("the practice used the backend")
    }

    fn stop_recording(&mut self) {
        unreachable!("the practice used the backend")
    }

    fn discard(&mut self) {
        unreachable!("the practice used the backend")
    }

    fn draft(&self) -> Option<Draft> {
        unreachable!("the practice used the backend")
    }

    fn send_recording(&mut self, _: bool) -> Result<(), String> {
        unreachable!("the practice used the backend")
    }

    fn line(&self, _: ChatId, _: &Message) -> Option<Line> {
        unreachable!("the practice used the backend")
    }

    fn play(&mut self, _: Option<(ChatId, &Message)>) -> Result<(), String> {
        unreachable!("the practice used the backend")
    }

    fn playing(&self) -> Option<Playing> {
        unreachable!("the practice used the backend")
    }

    fn set_speed(&mut self, _: Speed) {
        unreachable!("the practice used the backend")
    }
}

impl Unlocking for Panicking {
    fn system_unlock(&self) -> SystemUnlock {
        unreachable!("the practice used the backend")
    }

    fn turn_on_system_unlock(&mut self, _: &str) -> Result<(), Refusal> {
        unreachable!("the practice used the backend")
    }

    fn turn_off_system_unlock(&mut self) -> Result<(), String> {
        unreachable!("the practice used the backend")
    }
}

impl crate::updates::Updating for Panicking {
    fn updates(&self) -> Vec<crate::updates::Shown> {
        Vec::new()
    }

    fn audience(&self) -> Vec<ChatId> {
        Vec::new()
    }

    fn set_audience(&mut self, _: ChatId, _: bool) -> Result<(), String> {
        unreachable!("the practice used the backend")
    }

    fn post(&mut self, _: &str) -> Result<(), String> {
        unreachable!("the practice used the backend")
    }

    fn post_chosen(&mut self) -> Result<(), String> {
        unreachable!("the practice used the backend")
    }

    fn take_back_update(&mut self, _: alkanet_envelope_core::EventId) -> Result<(), String> {
        unreachable!("the practice used the backend")
    }

    fn hide_updates(&mut self, _: ChatId, _: bool) -> Result<(), String> {
        unreachable!("the practice used the backend")
    }
}

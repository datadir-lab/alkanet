// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Calls with pretended people, for pictures and tests.

use crate::Ended;
use crate::pretended::Pretended;
use alkanet_messaging_core::Phase;
use alkanet_messaging_ui::{Calling, ChatId};

/// Whether calls with Ana are allowed, her call, and why the last one ended by itself. Pretended Tor runs
/// only while a call rings or runs.
#[derive(Clone, Copy, Default)]
pub struct Calls {
    pub allowed: bool,
    pub call: Option<Phase>,
    pub ended: Option<Ended>,
}

impl Calling for Pretended {
    fn allow_calls(&mut self, _: ChatId, on: bool) -> Result<(), String> {
        self.calls.allowed = on;
        Ok(())
    }

    fn start_call(&mut self, _: ChatId) -> Result<(), String> {
        self.calls.call = Some(Phase::Calling);
        Ok(())
    }

    fn accept_call(&mut self, _: ChatId) -> Result<(), String> {
        self.calls.call = Some(Phase::Running);
        Ok(())
    }

    fn hang_up(&mut self, _: ChatId) {
        self.calls.call = None;
    }

    fn call_ended(&mut self) -> Option<String> {
        self.calls.ended.take().map(Ended::text)
    }
}

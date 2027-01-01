// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Calls with pretended people, for pictures and tests.

use crate::pretended::Pretended;
use alkanet_messaging_core::Phase;
use alkanet_messaging_ui::{Calling, ChatId};

impl Calling for Pretended {
    fn allow_calls(&mut self, _: ChatId, on: bool) -> Result<(), String> {
        self.calls = on;
        Ok(())
    }

    fn start_call(&mut self, _: ChatId) -> Result<(), String> {
        self.call = Some(Phase::Calling);
        Ok(())
    }

    fn accept_call(&mut self, _: ChatId) -> Result<(), String> {
        self.call = Some(Phase::Running);
        Ok(())
    }

    fn hang_up(&mut self, _: ChatId) {
        self.call = None;
    }
}

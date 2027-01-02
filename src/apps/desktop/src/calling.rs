// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Voice calls of this device, see ADR-0069. They start only while Tor runs.

use crate::errors::explain;
use crate::running::Running;
use alkanet_messaging_ui::{Calling, ChatId, tr};

impl Calling for Running {
    fn allow_calls(&mut self, with: ChatId, on: bool) -> Result<(), String> {
        let device = self.of(with.account)?;
        let changed = device.act(|client, _| client.allow_calls(with.with, on));
        changed.map_err(explain)
    }

    fn start_call(&mut self, with: ChatId) -> Result<(), String> {
        if alkanet_messaging_ui::Backend::is_tor_missing(self) {
            return Err(tr!("call.no-tor").to_owned());
        }
        let device = self.of(with.account)?;
        let started = device.act(|client, moment| client.start_call(with.with, moment));
        started.map_err(explain)
    }

    fn accept_call(&mut self, with: ChatId) -> Result<(), String> {
        let device = self.of(with.account)?;
        let accepted = device.act(|client, mut moment| {
            let rings = client.current_call(moment.again());
            let is_theirs = rings.is_some_and(|(them, _)| them == with.with);
            if is_theirs {
                client.accept_call(moment)
            } else {
                Err(alkanet_messaging_core::CommandError::NotPossible)
            }
        });
        accepted.map_err(explain)
    }

    fn hang_up(&mut self, with: ChatId) {
        if let Ok(device) = self.of(with.account) {
            device.act(|client, mut moment| {
                let call = client.current_call(moment.again());
                if call.is_some_and(|(them, _)| them == with.with) {
                    let _ = client.hang_up(moment);
                }
            });
        }
    }

    fn call_ended(&mut self) -> Option<String> {
        self.call.ended().map(crate::Ended::text)
    }
}

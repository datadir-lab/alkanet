// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! When the app locks. The private account keeps it, and it counts for both. See ADR-0049.

use crate::running::Running;
use alkanet_messaging_core::Habits;
use alkanet_messaging_ui::Locking;

impl Locking for Running {
    fn habits(&self) -> Habits {
        self.private.act(|client, _| client.habits())
    }

    fn set_habits(&mut self, habits: Habits) {
        self.private.act(|client, _| client.set_habits(habits));
    }

    fn seconds(&self) -> u64 {
        self.private.act(|_, moment| moment.now / 1_000)
    }
}

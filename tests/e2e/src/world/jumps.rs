// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Skipping steps in which nobody has anything due. The world does the same as without, only faster.

use super::{STEP, World};
use crate::person::{Person, START};
use std::time::Duration;

impl World {
    /// Turns skipping quiet steps on or off. It is on from the start.
    pub const fn set_jumps(&mut self, on: bool) {
        self.jumps = on;
    }

    /// What happened, one line for each delivery, crash and answer to an app that was restarted since.
    #[must_use]
    pub fn events(&self) -> &[String] {
        &self.events
    }

    /// Until when a step may wait for a delivery: the next step, or with jumps the last step before someone has
    /// something due, or the first step at or after `limit`.
    ///
    /// A skipped step would only have called `due`, which returns nothing and changes nothing then. The network
    /// delivers whatever arrives earlier, at the same time as without jumps.
    pub(super) fn step_deadline(&self, limit: Duration) -> Duration {
        let now = self.network.now();
        let first = self.people.iter().filter_map(Person::next_due).min();
        let due = first.map(|at| Duration::from_millis(at.saturating_sub(START)));
        let steps = if self.jumps {
            let until = due.map_or(limit, |due| due.min(limit));
            steps_until(now, until)
        } else {
            1
        };
        now + STEP * steps
    }
}

/// How many steps from `now` reach `until`, at least one.
fn steps_until(now: Duration, until: Duration) -> u32 {
    let left = until.saturating_sub(now).as_nanos();
    let steps = left.div_ceil(STEP.as_nanos()).max(1);
    u32::try_from(steps).expect("simulations are short")
}

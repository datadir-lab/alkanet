// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The end of the network, and what it says when tests failed.

use super::Network;
use e2e_tests::process::Program;
use std::net::TcpStream;

/// How many lines of a Tor program a failure shows.
const SAID: usize = 60;

impl Network {
    /// Stops everything, and checks that nothing is left. A test that failed may have left a program running, so
    /// the failed tests are named first.
    ///
    /// # Panics
    /// If a folder or Tor is left.
    pub fn stop(self, failed: &[&str]) {
        let (folder, port) = (self.folder.clone(), self.port);
        drop(self);
        let after = if failed.is_empty() {
            String::new()
        } else {
            format!(", after these tests failed: {}", failed.join(", "))
        };
        assert!(!folder.exists(), "{} is left{after}", folder.display());
        let answer = TcpStream::connect(("127.0.0.1", port));
        assert!(answer.is_err(), "Tor still runs{after}");
    }

    /// The last lines of the Tor program of the onion services, for the message of a failure: whether it
    /// published their descriptors, and when.
    ///
    /// # Panics
    /// Never, because nobody panics while holding the programs.
    #[must_use]
    pub fn services_said(&self) -> String {
        let mut programs = self.programs.lock().expect("nobody panics here");
        let said = programs
            .get_mut(self.services_at)
            .map_or_default(Program::said);
        let lines: Vec<&str> = said.lines().collect();
        lines[lines.len().saturating_sub(SAID)..].join("\n")
    }
}

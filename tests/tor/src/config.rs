// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What each Tor program is told.

use std::path::Path;

/// For everyone. The network has only our own authorities, and even a mistake cannot connect elsewhere, because
/// connections from this address cannot leave the computer.
pub const EVERYONE: &str = "\
TestingTorNetwork 1
Address 127.0.0.1
OutboundBindAddress 127.0.0.1
PathsNeededToBuildCircuits 0.67
V3AuthNIntervalsValid 2
Log notice stdout
NoExec 1
";

/// They forward for others, but never to the internet.
pub const RELAY: &str = "\
ExitPolicy reject *:*
AssumeReachable 1
SocksPort 0
";

/// Agrees on the list of relays every 20 seconds, instead of every hour.
pub const AUTHORITY: &str = "\
AuthoritativeDirectory 1
V3AuthoritativeDirectory 1
ContactInfo nobody
TestingV3AuthInitialVotingInterval 20
TestingV3AuthInitialVoteDelay 4
TestingV3AuthInitialDistDelay 4
V3AuthVotingInterval 20
V3AuthVoteDelay 4
V3AuthDistDelay 4
TestingDirAuthVoteGuard *
TestingDirAuthVoteHSDir *
TestingDirAuthVoteExit *
TestingMinExitFlagThreshold 0
AuthDirMaxServersPerAddr 0
";

/// The Tor program that people have.
pub fn client(port: u16) -> String {
    format!("ClientOnly 1\nSocksPort 127.0.0.1:{port} OnionTrafficOnly\n")
}

/// Tor names the circuit of each connection in a first line, so that tests can tell them apart.
pub fn service(folder: &Path, port: u16) -> String {
    format!(
        "HiddenServiceDir {}\nHiddenServicePort 4600 127.0.0.1:{port}\n\
         HiddenServiceExportCircuitID haproxy\n",
        folder.display()
    )
}

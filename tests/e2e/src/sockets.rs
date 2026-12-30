// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Real TCP connections to a relay, with the bytes and segments that the system counted for each. The counts
//! come from `TCP_INFO`, which `ss` reads. Only on Linux.

use alkanet_relays_core::MAX_MESSAGE;
use alkanet_routes_direct::{PATIENCE, exchange};
use std::io::Read;
use std::net::TcpStream;
use std::ops::AddAssign;
use std::process::Command;

/// What one or more connections sent and received. Bytes are the TCP payload, without headers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counted {
    pub connections: u64,
    pub bytes_out: u64,
    pub bytes_in: u64,
    pub segments_out: u64,
    pub segments_in: u64,
}

impl AddAssign for Counted {
    fn add_assign(&mut self, other: Self) {
        self.connections += other.connections;
        self.bytes_out += other.bytes_out;
        self.bytes_in += other.bytes_in;
        self.segments_out += other.segments_out;
        self.segments_in += other.segments_in;
    }
}

/// Sends one request to a relay on this computer, as the direct route does, and counts the connection from
/// its first to its last segment. `None` if anything fails.
#[must_use]
pub fn ask_and_count(relay: &str, request: &[u8]) -> Option<(Vec<u8>, Counted)> {
    let mut connection = TcpStream::connect(relay).ok()?;
    connection.set_read_timeout(Some(PATIENCE)).ok()?;
    let answer = exchange(&mut connection, request, MAX_MESSAGE).ok()?;
    // The relay hangs up after its answer, so its FIN has arrived when nothing more can be read.
    connection.read_to_end(&mut Vec::new()).ok()?;
    let port = connection.local_addr().ok()?.port();
    let listed = Command::new("ss")
        .args([
            "-tinH",
            "state",
            "close-wait",
            "sport",
            "=",
            &format!(":{port}"),
        ])
        .output()
        .ok()?;
    let mut counted = counters(&String::from_utf8_lossy(&listed.stdout))?;
    drop(connection);
    // Closing sends our FIN, which also carries any acknowledgement still pending, and the relay acknowledges
    // it. Neither had happened when the system was asked.
    counted.segments_out += 1;
    counted.segments_in += 1;
    Some((answer, counted))
}

/// The counters in the output of `ss -ti` for one connection.
fn counters(listed: &str) -> Option<Counted> {
    let value = |name: &str| {
        let words = listed.split_whitespace();
        let mut found = words.filter_map(|word| word.strip_prefix(name)?.strip_prefix(':'));
        found.next_back().and_then(|number| number.parse().ok())
    };
    Some(Counted {
        connections: 1,
        bytes_out: value("bytes_acked").unwrap_or(0),
        bytes_in: value("bytes_received").unwrap_or(0),
        segments_out: value("segs_out")?,
        segments_in: value("segs_in")?,
    })
}

#[cfg(test)]
mod tests {
    use super::{Counted, counters};

    #[test]
    fn reads_the_counters_that_ss_prints() {
        let listed = "0 0 127.0.0.1:41000 127.0.0.1:4600\n\t cubic wscale:7,7 rto:204 \
                      bytes_sent:120 bytes_acked:121 bytes_received:300 segs_out:5 segs_in:4 \
                      data_segs_out:1 data_segs_in:1 send 1Gbps";
        let expected = Counted {
            connections: 1,
            bytes_out: 121,
            bytes_in: 300,
            segments_out: 5,
            segments_in: 4,
        };
        assert_eq!(counters(listed), Some(expected));
        assert_eq!(counters(""), None, "no connection was listed");
    }
}

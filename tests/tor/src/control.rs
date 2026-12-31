// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The control port of a Tor program of the test network, to read what it counted. Only on `127.0.0.1`, with the
//! cookie that Tor writes into its own folder. The app never opens one.

use std::fmt::Write as _;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::path::Path;

/// The settings that open it.
#[must_use]
pub fn settings(port: u16) -> String {
    format!("ControlPort 127.0.0.1:{port}\nCookieAuthentication 1\n")
}

/// Bytes that a Tor program read from and wrote to the network since it started.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Traffic {
    pub read: u64,
    pub written: u64,
}

/// Asks the Tor program with this control port and data folder what it counted.
///
/// # Panics
/// If it does not answer as the control protocol says.
#[must_use]
pub fn traffic(port: u16, data: &Path) -> Traffic {
    let cookie = fs::read(data.join("control_auth_cookie")).expect("Tor wrote its cookie");
    let mut hex = String::new();
    for byte in cookie {
        write!(hex, "{byte:02x}").expect("text can always grow");
    }
    let mut connection = TcpStream::connect(("127.0.0.1", port)).expect("Tor listens");
    let ask = format!("AUTHENTICATE {hex}\r\nGETINFO traffic/read traffic/written\r\nQUIT\r\n");
    connection.write_all(ask.as_bytes()).expect("Tor reads");
    let lines = BufReader::new(connection).lines().map_while(Result::ok);
    let answer: Vec<String> = lines.collect();
    counted(&answer).unwrap_or_else(|| panic!("Tor answered {answer:?}"))
}

/// The counters in the answer to `GETINFO`. Section 3.9 of <https://spec.torproject.org/control-spec>.
fn counted(lines: &[String]) -> Option<Traffic> {
    let value = |name: &str| {
        let found = lines.iter().find_map(|line| line.strip_prefix(name))?;
        found.trim().parse().ok()
    };
    Some(Traffic {
        read: value("250-traffic/read=")?,
        written: value("250-traffic/written=")?,
    })
}

#[cfg(test)]
mod tests {
    use super::{Traffic, counted};

    #[test]
    fn reads_the_counters_in_an_answer() {
        let answer = [
            "250 OK",
            "250-traffic/read=1200",
            "250-traffic/written=340",
            "250 OK",
        ];
        let answer: Vec<String> = answer.iter().map(ToString::to_string).collect();
        let expected = Traffic {
            read: 1200,
            written: 340,
        };
        assert_eq!(counted(&answer), Some(expected));
        assert_eq!(counted(&answer[..1]), None, "a refusal has no counters");
    }
}

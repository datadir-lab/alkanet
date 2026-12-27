// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Who programs on this computer are connected with, as the system tells it.

use std::net::SocketAddr;
use std::process::Command;

/// Every address in use by these processes, their own and those on the other side.
///
/// # Panics
/// If the system does not tell it.
#[must_use]
pub fn of(processes: &[u32]) -> Vec<SocketAddr> {
    let numbers: Vec<String> = processes.iter().map(u32::to_string).collect();
    let listed = numbers.join(",");
    let (program, arguments): (&str, &[&str]) = match std::env::consts::OS {
        "windows" => ("netstat", &["-ano"]),
        "macos" => ("lsof", &["-nP", "-i", "-a", "-p", &listed]),
        _ => ("ss", &["-Htunap"]),
    };
    let output = Command::new(program).args(arguments).output();
    let output = output.expect("the system lists connections").stdout;
    let output = String::from_utf8_lossy(&output);
    let ours = |line: &&str| numbers.iter().any(|number| belongs(line, number));
    output.lines().filter(ours).flat_map(addresses).collect()
}

fn belongs(line: &str, process: &str) -> bool {
    let mut words = line.split(|byte: char| !byte.is_ascii_alphanumeric());
    words.any(|word| word == process)
}

fn addresses(line: &str) -> Vec<SocketAddr> {
    let words = line.split_whitespace().flat_map(|word| word.split("->"));
    words.filter_map(|word| word.parse().ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::{addresses, belongs, of};
    use std::net::TcpListener;

    #[test]
    fn reads_what_each_system_prints() {
        let windows = "  TCP    127.0.0.1:20001   203.0.113.7:443   ESTABLISHED   4242";
        let linux =
            r#"tcp ESTAB 0 0 127.0.0.1:20001 203.0.113.7:443 users:(("tor",pid=4242,fd=9))"#;
        let mac = "tor 4242 me 9u IPv4 0x1 0t0 TCP 127.0.0.1:20001->203.0.113.7:443 (ESTABLISHED)";
        for line in [windows, linux, mac] {
            assert!(belongs(line, "4242") && !belongs(line, "424"), "{line}");
            let found: Vec<_> = addresses(line).iter().map(ToString::to_string).collect();
            assert_eq!(found, ["127.0.0.1:20001", "203.0.113.7:443"]);
        }
    }

    #[test]
    fn finds_what_this_process_has_open() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let ours = of(&[std::process::id()]);
        assert!(ours.contains(&listener.local_addr().unwrap()), "{ours:?}");
    }
}

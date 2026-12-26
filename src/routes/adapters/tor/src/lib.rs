// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Connections through a Tor program on this computer, for the mode `Private`. See ADR-0026.
//!
//! We speak SOCKS 5 (RFC 1928 and 1929) with it. This crate connects to nothing but this computer, and
//! never looks up a name itself.

use std::fmt::Write as _;
use std::io::{self, ErrorKind, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Where Tor usually listens.
pub const USUAL_PORT: u16 = 9050;
/// Finding an onion service can take this long.
pub const PATIENCE: Duration = Duration::from_secs(60);

/// The version of the login, and a name with its length.
const USER: &[u8] = b"\x01\x07alkanet";
const VERSION: u8 = 5;
const PASSWORD: u8 = 2;
const CONNECT: u8 = 1;
const NAME: u8 = 3;

/// The Tor program of this computer.
#[derive(Debug)]
pub struct Tor {
    port: u16,
    running: AtomicBool,
}

impl Tor {
    #[must_use]
    pub const fn new(port: u16) -> Self {
        Self {
            port,
            running: AtomicBool::new(true),
        }
    }

    /// Whether Tor answered the last time we needed it.
    #[must_use]
    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::Relaxed)
    }

    /// Connects to an onion service, given as host and port. Tor uses separate paths for different lanes, so
    /// that nobody can tell that they belong together.
    ///
    /// # Errors
    /// If Tor is not running, cannot reach the service, or this is not an onion service.
    pub fn connect(&self, service: &str, lane: &[u8]) -> io::Result<TcpStream> {
        let (host, port) = split(service).ok_or(ErrorKind::InvalidInput)?;
        let greeted = self.greet(lane);
        self.running.store(greeted.is_ok(), Ordering::Relaxed);
        let mut connection = greeted?;
        let length = u8::try_from(host.len()).map_err(|_| ErrorKind::InvalidInput)?;
        let start = [VERSION, CONNECT, 0, NAME, length];
        connection.write_all(&[&start, host.as_bytes(), &port.to_be_bytes()].concat())?;
        read_answer(&mut connection)?;
        Ok(connection)
    }

    /// Opens a connection to Tor. The name and password are not secret: Tor keeps connections with different
    /// ones apart.
    fn greet(&self, lane: &[u8]) -> io::Result<TcpStream> {
        let tor = SocketAddr::from((Ipv4Addr::LOCALHOST, self.port));
        let mut connection = TcpStream::connect_timeout(&tor, PATIENCE)?;
        connection.set_read_timeout(Some(PATIENCE))?;
        connection.set_write_timeout(Some(PATIENCE))?;
        connection.write_all(&[VERSION, 1, PASSWORD])?;
        expect(&mut connection, [VERSION, PASSWORD])?;
        let mut password = String::new();
        for byte in lane {
            write!(password, "{byte:02x}").expect("text can always grow");
        }
        let length = u8::try_from(password.len()).map_err(|_| ErrorKind::InvalidInput)?;
        connection.write_all(&[USER, &[length], password.as_bytes()].concat())?;
        expect(&mut connection, [1, 0])?;
        Ok(connection)
    }
}

/// Anything else than an onion service is refused, also if the caller made a mistake.
fn split(service: &str) -> Option<(&str, u16)> {
    let (host, port) = service.rsplit_once(':')?;
    host.strip_suffix(".onion")?;
    Some((host, port.parse().ok()?))
}

fn expect(connection: &mut impl Read, wanted: [u8; 2]) -> io::Result<()> {
    let mut found = [0; 2];
    connection.read_exact(&mut found)?;
    if found == wanted {
        Ok(())
    } else {
        // Without separate lanes, a relay could connect all our mailboxes. We rather do not connect.
        Err(io::Error::new(
            ErrorKind::InvalidData,
            "this is not Tor, or it does not keep lanes apart",
        ))
    }
}

/// Reads whether Tor reached the service, up to the first byte that the service sends.
fn read_answer(connection: &mut impl Read) -> io::Result<()> {
    let mut start = [0; 4];
    connection.read_exact(&mut start)?;
    let [version, result, _, kind] = start;
    if version != VERSION {
        return Err(ErrorKind::InvalidData.into());
    }
    if result != 0 {
        return Err(ErrorKind::HostUnreachable.into());
    }
    let length = match kind {
        1 => 4,
        4 => 16,
        NAME => {
            let mut length = [0];
            connection.read_exact(&mut length)?;
            usize::from(length[0])
        }
        _ => return Err(ErrorKind::InvalidData.into()),
    };
    let mut address_and_port = vec![0; length + 2];
    connection.read_exact(&mut address_and_port)
}

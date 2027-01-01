// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Connections through a Tor program on this computer, for the mode `Private`. See ADR-0026 and
//! ADR-0029.
//!
//! We speak SOCKS 5 (RFC 1928 and 1929) with it. This crate connects to nothing but this computer, and
//! never looks up a name itself.

mod own;
mod pins;

pub use own::Own;
pub use pins::{Pin, pinned};

use crate::own::Launcher;
use std::fmt::{self, Debug, Formatter, Write as _};
use std::io::{self, ErrorKind, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Where Tor usually listens.
pub const USUAL_PORT: u16 = 9050;
/// Finding an onion service can take this long.
pub const PATIENCE: Duration = Duration::from_secs(60);

/// The other side of a call can take 5 minutes to come, see ADR-0069.
const CALL_PATIENCE: Duration = Duration::from_secs(315);
/// The relay's answer to a request to join a call is short.
const MAX_CALL_ANSWER: usize = 1_024;

/// The version of the login, and a name with its length.
const USER: &[u8] = b"\x01\x07alkanet";
const VERSION: u8 = 5;
const PASSWORD: u8 = 2;
const CONNECT: u8 = 1;
const NAME: u8 = 3;

/// The Tor program of this computer.
pub struct Tor {
    source: Source,
    running: AtomicBool,
}

enum Source {
    /// Someone else started it.
    Port(u16),
    Own(Launcher),
}

impl Debug for Tor {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Tor").finish_non_exhaustive()
    }
}

impl Tor {
    /// A Tor program that already listens on this port.
    #[must_use]
    pub const fn new(port: u16) -> Self {
        Self {
            source: Source::Port(port),
            running: AtomicBool::new(true),
        }
    }

    /// Our own Tor program. It starts when it is needed first, and again if it ended. It stops with this value.
    #[must_use]
    pub const fn own(own: Own) -> Self {
        Self {
            source: Source::Own(Launcher::new(own)),
            running: AtomicBool::new(true),
        }
    }

    /// The process of our own program, once it was needed.
    #[must_use]
    pub fn process(&self) -> Option<u32> {
        match &self.source {
            Source::Port(_) => None,
            Source::Own(launcher) => launcher.process(),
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

    /// Joins a call at a relay's onion service, on a lane of its own (ADR-0069). `request` is the sealed request
    /// to join; the relay's sealed answer comes back with the connection, which then carries the frames.
    ///
    /// # Errors
    /// For the reasons of [`Tor::connect`], or if the relay does not answer. There is no other route.
    pub fn join_call(
        &self,
        service: &str,
        lane: &[u8],
        request: &[u8],
    ) -> io::Result<(TcpStream, Vec<u8>)> {
        let mut connection = self.connect(service, lane)?;
        connection.set_read_timeout(Some(CALL_PATIENCE))?;
        write_message(&mut connection, request)?;
        let answer = read_message(&mut connection)?;
        connection.set_read_timeout(Some(PATIENCE))?;
        Ok((connection, answer))
    }

    /// Opens a connection to Tor. The name and password are not secret: Tor keeps connections with different
    /// ones apart.
    fn greet(&self, lane: &[u8]) -> io::Result<TcpStream> {
        let port = match &self.source {
            Source::Port(port) => *port,
            Source::Own(launcher) => launcher.port()?,
        };
        let tor = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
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

/// A message with its 4-byte length in front, as relays read it.
fn write_message(connection: &mut impl Write, message: &[u8]) -> io::Result<()> {
    let length = u32::try_from(message.len()).map_err(|_| ErrorKind::InvalidInput)?;
    connection.write_all(&[&length.to_be_bytes(), message].concat())
}

fn read_message(connection: &mut impl Read) -> io::Result<Vec<u8>> {
    let mut length = [0; 4];
    connection.read_exact(&mut length)?;
    let length = usize::try_from(u32::from_be_bytes(length)).map_err(|_| ErrorKind::InvalidData)?;
    if length > MAX_CALL_ANSWER {
        return Err(ErrorKind::InvalidData.into());
    }
    let mut message = vec![0; length];
    connection.read_exact(&mut message)?;
    Ok(message)
}

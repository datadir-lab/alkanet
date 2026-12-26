// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A direct TCP connection, for the mode `Fast`. The relay and the network in between see our IP address.

use std::io::{self, ErrorKind, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

/// How long either side waits for the other.
pub const PATIENCE: Duration = Duration::from_secs(10);

/// Sends one request to a relay, given as host and port, and returns its answer.
///
/// # Errors
/// If the relay cannot be reached, is too slow, or answers with more than `limit` bytes.
pub fn ask(relay: &str, request: &[u8], limit: usize) -> io::Result<Vec<u8>> {
    let mut last = io::Error::from(ErrorKind::AddrNotAvailable);
    for address in relay.to_socket_addrs()? {
        match TcpStream::connect_timeout(&address, PATIENCE) {
            Ok(mut connection) => {
                connection.set_read_timeout(Some(PATIENCE))?;
                connection.set_write_timeout(Some(PATIENCE))?;
                return exchange(&mut connection, request, limit);
            }
            Err(error) => last = error,
        }
    }
    Err(last)
}

/// Sends one request over a connection, and returns the answer.
///
/// # Errors
/// If the connection fails, or the answer has more than `limit` bytes.
pub fn exchange(
    connection: &mut (impl Read + Write),
    request: &[u8],
    limit: usize,
) -> io::Result<Vec<u8>> {
    write(connection, request)?;
    read(connection, limit)
}

/// Writes a message with its length in front.
///
/// # Errors
/// If the message is larger than 4 GiB, or the connection fails.
pub fn write(connection: &mut impl Write, message: &[u8]) -> io::Result<()> {
    let length = u32::try_from(message.len()).map_err(|_| ErrorKind::InvalidInput)?;
    connection.write_all(&[&length.to_be_bytes(), message].concat())?;
    connection.flush()
}

/// Reads a message of at most `limit` bytes. Nothing is reserved for more than that.
///
/// # Errors
/// If the message is larger, or the connection ends early.
pub fn read(connection: &mut impl Read, limit: usize) -> io::Result<Vec<u8>> {
    let mut length = [0; 4];
    connection.read_exact(&mut length)?;
    let length = usize::try_from(u32::from_be_bytes(length)).unwrap_or(usize::MAX);
    if length > limit {
        return Err(ErrorKind::InvalidData.into());
    }
    let mut message = vec![0; length];
    connection.read_exact(&mut message)?;
    Ok(message)
}

#[cfg(test)]
mod tests {
    use super::{ask, read, write};
    use std::io::ErrorKind;
    use std::net::TcpListener;
    use std::thread;

    #[test]
    fn messages_survive_and_limits_hold() {
        let mut wire = Vec::new();
        write(&mut wire, b"hello").unwrap();
        assert_eq!(wire, b"\0\0\0\x05hello");
        assert_eq!(read(&mut wire.as_slice(), 5).unwrap(), b"hello");
        let too_large = read(&mut wire.as_slice(), 4).unwrap_err();
        assert_eq!(too_large.kind(), ErrorKind::InvalidData);
        let cut = read(&mut &wire[..7], 5).unwrap_err();
        assert_eq!(cut.kind(), ErrorKind::UnexpectedEof);
    }

    #[test]
    fn asks_over_a_real_connection() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let relay = listener.local_addr().unwrap().to_string();
        let server = thread::spawn(move || {
            let (mut connection, _) = listener.accept().unwrap();
            let mut request = read(&mut connection, 100).unwrap();
            request.reverse();
            write(&mut connection, &request).unwrap();
        });
        assert_eq!(ask(&relay, b"abc", 100).unwrap(), b"cba");
        server.join().unwrap();
        assert!(
            ask(&relay, b"abc", 100).is_err(),
            "nobody is listening any more"
        );
    }
}

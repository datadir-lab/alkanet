// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Calls at this relay (ADR-0069). Two connections with the same token meet, and then each copies the sealed
//! frames of its side to the other. Nothing about a call is logged.

use alkanet_relays_core::{CALL_FRAME, Joined, Leg, MEET_WAIT, Meetings, Refusal, Response, Token};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

/// Two connections that met.
pub struct Pairing {
    meeting: u64,
    leg: Leg,
    other: TcpStream,
}

/// The first side of each meeting that waits: its connection, and how to wake it.
type Waiting = HashMap<u64, (TcpStream, Sender<TcpStream>)>;

#[derive(Default)]
pub struct Calls {
    /// Always locked before `meetings`, so that the second side cannot come before the first is waiting.
    waiting: Mutex<Waiting>,
    meetings: Mutex<Meetings>,
}

/// Milliseconds since 1970.
pub fn now() -> u64 {
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    now.map_or(0, |now| u64::try_from(now.as_millis()).unwrap_or(u64::MAX))
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Calls {
    /// Joins a call. The first side waits here for the second one, at most [`MEET_WAIT`].
    pub fn meet(&self, token: Token, own: &TcpStream) -> (Response, Option<Pairing>) {
        let refused = |refusal| (Response::Refused(refusal), None);
        let Ok(mine) = own.try_clone() else {
            return refused(Refusal::Full);
        };
        let mut waiting = locked(&self.waiting);
        let joined = locked(&self.meetings).join(token, now());
        let (meeting, leg, other) = match joined {
            Joined::Refused(refusal) => return refused(refusal),
            Joined::Met { meeting } => {
                let Some((first, wake)) = waiting.remove(&meeting) else {
                    drop(waiting);
                    self.hang_up(meeting);
                    return refused(Refusal::Expired);
                };
                if wake.send(mine).is_err() {
                    drop(waiting);
                    self.hang_up(meeting);
                    return refused(Refusal::Expired);
                }
                (meeting, Leg::Second, first)
            }
            Joined::Waiting { meeting } => {
                let (wake, woken) = channel();
                waiting.insert(meeting, (mine, wake));
                drop(waiting);
                let Ok(second) = woken.recv_timeout(Duration::from_millis(MEET_WAIT)) else {
                    locked(&self.waiting).remove(&meeting);
                    self.hang_up(meeting);
                    return refused(Refusal::Expired);
                };
                (meeting, Leg::First, second)
            }
        };
        (
            Response::Met,
            Some(Pairing {
                meeting,
                leg,
                other,
            }),
        )
    }

    /// Copies frames from our side to the other until either side leaves or breaks a limit. Then both close.
    pub fn carry(&self, pairing: Pairing, mut own: TcpStream) {
        let Pairing {
            meeting,
            leg,
            mut other,
        } = pairing;
        let mut frame = [0; CALL_FRAME];
        while own.read_exact(&mut frame).is_ok() {
            let allowed = locked(&self.meetings).frame(meeting, leg, frame.len(), now());
            if allowed.is_err() || other.write_all(&frame).is_err() {
                break;
            }
        }
        self.hang_up(meeting);
        let _ = own.shutdown(Shutdown::Both);
        let _ = other.shutdown(Shutdown::Both);
    }

    fn hang_up(&self, meeting: u64) {
        locked(&self.meetings).hang_up(meeting);
    }
}

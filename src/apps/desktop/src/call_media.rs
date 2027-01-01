// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The sound of a running call (ADR-0062). It joins the relay only through Tor, and the microphone is on only
//! while the call runs and its line exists.

use crate::running::Hosted;
use crate::sound::{CallMicrophone, CallSpeaker, Sounds};
use alkanet_calls_core::CallId;
use alkanet_calls_line::{Connection, Line};
use alkanet_crypto_calls::call_keys;
use alkanet_crypto_core::{CALL_SECRET, RelayKey, RequestSealer, Side};
use alkanet_crypto_signal::{Requests, SystemRandom};
use alkanet_relays_core::{Request, Response, Token};
use alkanet_routes_core::{call_address, key};
use alkanet_routes_tor::Tor;
use std::io::{self, ErrorKind, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use zeroize::Zeroize;

/// What both sides need to meet, copied out of the client. Erased when dropped.
struct Meeting {
    id: CallId,
    side: Side,
    offer: [u8; CALL_SECRET],
    answer: [u8; CALL_SECRET],
    token: [u8; 32],
    relay: String,
}

impl Drop for Meeting {
    fn drop(&mut self) {
        self.offer.zeroize();
        self.answer.zeroize();
        self.token.zeroize();
    }
}

fn meeting(device: &Hosted) -> Option<Meeting> {
    device.act(|client, _| {
        let relay = client.meeting_relay()?.to_owned();
        let running = client.running_call()?;
        Some(Meeting {
            id: running.id,
            side: running.side,
            offer: running.offer,
            answer: running.answer,
            token: running.token,
            relay,
        })
    })
}

/// The stream to the relay, through Tor.
struct Joined(TcpStream);

impl Read for Joined {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.0.read(buffer)
    }
}

impl Write for Joined {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        self.0.write(buffer)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

impl Connection for Joined {
    fn share(&self) -> io::Result<Self> {
        self.0.try_clone().map(Self)
    }

    fn close(&self) {
        let _ = self.0.shutdown(Shutdown::Both);
    }
}

/// Joins the relay's onion service. There is no other route: without it, the call has no sound.
fn join(tor: &Tor, meeting: &Meeting) -> io::Result<Joined> {
    let service = call_address(&meeting.relay).ok_or(ErrorKind::Unsupported)?;
    let relay = RelayKey(key(&meeting.relay).ok_or(ErrorKind::InvalidInput)?);
    let request = Request::Meet {
        token: Token(meeting.token),
    };
    let sealed = Requests.seal_request(relay, &request.encode(), &mut SystemRandom);
    let (sealed, answer_key) = sealed.map_err(|_| ErrorKind::InvalidInput)?;
    let lane = [b"call".as_slice(), &meeting.id.0].concat();
    let (stream, answer) = tor.join_call(service, &lane, &sealed)?;
    let answer = Requests.open_answer(&answer_key, &answer);
    let answer = answer.map_err(|_| ErrorKind::InvalidData)?;
    match Response::decode(&answer) {
        Ok(Response::Met) => Ok(Joined(stream)),
        _ => Err(ErrorKind::ConnectionRefused.into()),
    }
}

/// The line of one running call, once the relay joined both sides.
struct Media {
    id: CallId,
    stopped: Arc<AtomicBool>,
    line: Arc<Mutex<Option<Line<Joined>>>>,
}

impl Media {
    fn start(tor: Arc<Tor>, sounds: &Sounds, meeting: Meeting) -> Self {
        // The call was accepted: from now on the microphone is on, and the screen says so.
        let sound = CallMicrophone::start(sounds)
            .and_then(|microphone| CallSpeaker::start().map(|speaker| (microphone, speaker)));
        let stopped = Arc::new(AtomicBool::new(false));
        let line = Arc::new(Mutex::new(None));
        let (id, is_stopped, slot) = (meeting.id, Arc::clone(&stopped), Arc::clone(&line));
        thread::spawn(move || {
            let Ok(joined) = join(&tor, &meeting) else {
                return;
            };
            let Ok(keys) = call_keys(&meeting.offer, &meeting.answer, meeting.side) else {
                return;
            };
            let mut slot = slot.lock().unwrap_or_else(PoisonError::into_inner);
            if is_stopped.load(Ordering::SeqCst) {
                joined.close();
                return;
            }
            if let Ok((microphone, speaker)) = sound {
                *slot = Line::start(joined, keys, microphone, speaker).ok();
            }
        });
        Self { id, stopped, line }
    }
}

impl Drop for Media {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::SeqCst);
        drop(
            self.line
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take(),
        );
    }
}

/// The sound of the one call of this device.
pub(crate) struct CallSound {
    tor: Arc<Tor>,
    sounds: Sounds,
    media: Mutex<Option<Media>>,
}

impl CallSound {
    pub fn new(tor: Arc<Tor>, sounds: Sounds) -> Self {
        let media = Mutex::new(None);
        Self { tor, sounds, media }
    }

    /// Starts the sound of a call that runs, and stops it when the call is over.
    pub fn follow(&self, private: &Hosted, public: Option<&Hosted>) {
        let running = meeting(private).or_else(|| public.and_then(meeting));
        let mut media = self.media.lock().unwrap_or_else(PoisonError::into_inner);
        let is_same = |media: &Media| running.as_ref().is_some_and(|it| it.id == media.id);
        if media.as_ref().is_some_and(is_same) {
            return;
        }
        *media = None;
        let tor = Arc::clone(&self.tor);
        *media = running.map(|meeting| Media::start(tor, &self.sounds, meeting));
    }
}

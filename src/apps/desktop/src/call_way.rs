// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The way of a call's sound in the app (ADR-0069): the microphone and the loudspeaker of this device, and the
//! relay only through Tor.

use crate::call_media::{CallWay, Flowing, Join, Meeting, Sound};
use crate::sound::{CallMicrophone, CallSpeaker, Sounds};
use alkanet_calls_line::{Connection, Line, Microphone, Speaker};
use alkanet_crypto_calls::call_keys;
use alkanet_crypto_core::{RelayKey, RequestSealer};
use alkanet_crypto_signal::{Requests, SystemRandom};
use alkanet_relays_core::{Request, Response, Token};
use alkanet_routes_core::{call_address, key};
use alkanet_routes_tor::Tor;
use alkanet_voice_core::BLOCK_SAMPLES;
use std::io::{self, ErrorKind, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::Arc;

/// The sound of this device, and the relay through Tor.
pub struct ThroughTor(pub Sounds);

impl CallWay for ThroughTor {
    fn sound(&self) -> Option<Sound> {
        let microphone = CallMicrophone::start(&self.0).ok()?;
        // If the loudspeaker does not start, the microphone stops again here.
        let speaker = CallSpeaker::start().ok()?;
        Some(Sound {
            microphone: Box::new(microphone),
            speaker: Box::new(speaker),
        })
    }

    fn joiner(&self) -> Arc<dyn Join> {
        Arc::new(Relay)
    }
}

/// The relay of the one who is called, only through Tor.
struct Relay;

impl Join for Relay {
    fn join(&self, tor: &Tor, meeting: &Meeting, sound: Sound) -> Option<Box<dyn Flowing>> {
        let joined = join(tor, meeting).ok()?;
        let keys = call_keys(&meeting.offer, &meeting.answer, meeting.side).ok();
        let Some(keys) = keys else {
            joined.close();
            return None;
        };
        let (microphone, speaker) = (Heard(sound.microphone), Played(sound.speaker));
        let line = Line::start(joined, keys, microphone, speaker).ok()?;
        Some(Box::new(line))
    }
}

impl<C: Connection + Send> Flowing for Line<C> {
    fn is_running(&self) -> bool {
        Line::is_running(self)
    }
}

struct Heard(Box<dyn Microphone>);

impl Microphone for Heard {
    fn take(&mut self, samples: &mut [i16; BLOCK_SAMPLES]) -> usize {
        self.0.take(samples)
    }
}

struct Played(Box<dyn Speaker>);

impl Speaker for Played {
    fn play(&mut self, samples: &[i16; BLOCK_SAMPLES]) {
        self.0.play(samples);
    }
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

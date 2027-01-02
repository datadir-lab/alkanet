// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Two lines talk over a connection in memory (ADR-0069). A checksum stands in for the keys.

use alkanet_calls_core::WIRE_FRAME;
use alkanet_calls_line::{Connection, Line, Microphone, Speaker};
use alkanet_crypto_core::{CryptoError, FRAME_TAG, FrameOpener, FrameSealer};
use alkanet_voice_core::BLOCK_SAMPLES;
use std::collections::VecDeque;
use std::io::{self, Read, Write};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Bytes on their way in one direction.
#[derive(Default)]
struct Pipe {
    bytes: Mutex<(VecDeque<u8>, bool)>,
    arrived: Condvar,
}

/// One end: reads from one pipe and writes into the other. It counts what it wrote.
#[derive(Clone)]
struct End {
    incoming: Arc<Pipe>,
    outgoing: Arc<Pipe>,
    written: Arc<Mutex<Vec<(Instant, usize)>>>,
}

fn pair() -> (End, End) {
    let (one, other) = (Arc::new(Pipe::default()), Arc::new(Pipe::default()));
    let end = |incoming: &Arc<Pipe>, outgoing: &Arc<Pipe>| End {
        incoming: Arc::clone(incoming),
        outgoing: Arc::clone(outgoing),
        written: Arc::default(),
    };
    (end(&one, &other), end(&other, &one))
}

impl Read for End {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let mut bytes = self
            .incoming
            .bytes
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        while bytes.0.is_empty() && !bytes.1 {
            bytes = self
                .incoming
                .arrived
                .wait(bytes)
                .unwrap_or_else(PoisonError::into_inner);
        }
        let count = buffer.len().min(bytes.0.len());
        for (place, byte) in buffer.iter_mut().zip(bytes.0.drain(..count)) {
            *place = byte;
        }
        Ok(count)
    }
}

impl Write for End {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        let mut bytes = self
            .outgoing
            .bytes
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if bytes.1 {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        bytes.0.extend(buffer);
        self.written
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((Instant::now(), buffer.len()));
        self.outgoing.arrived.notify_all();
        Ok(buffer.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Connection for End {
    fn share(&self) -> io::Result<Self> {
        Ok(self.clone())
    }

    fn close(&self) {
        for pipe in [&self.incoming, &self.outgoing] {
            pipe.bytes.lock().unwrap_or_else(PoisonError::into_inner).1 = true;
            pipe.arrived.notify_all();
        }
    }
}

struct Checksum;

fn tag(counter: u64, frame: &[u8]) -> [u8; FRAME_TAG] {
    let mut tag = [0; FRAME_TAG];
    for (at, byte) in counter.to_be_bytes().iter().chain(frame).enumerate() {
        tag[at % FRAME_TAG] ^= byte.rotate_left(u32::try_from(at % 7).expect("small"));
    }
    tag
}

impl FrameSealer for Checksum {
    fn seal(&self, counter: u64, frame: &[u8]) -> Result<Vec<u8>, CryptoError> {
        Ok([frame, &tag(counter, frame)].concat())
    }
}

impl FrameOpener for Checksum {
    fn open(&self, counter: u64, sealed: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let (frame, given) = sealed.split_at(sealed.len().saturating_sub(FRAME_TAG));
        (given == tag(counter, frame))
            .then(|| frame.to_vec())
            .ok_or(CryptoError::Invalid)
    }
}

/// Speaks a wave that goes up and down, or says nothing.
struct Voice(bool);

impl Microphone for Voice {
    fn take(&mut self, samples: &mut [i16; BLOCK_SAMPLES]) -> usize {
        if !self.0 {
            return 0;
        }
        for (at, sample) in samples.iter_mut().enumerate() {
            let place = i16::try_from(at % 40).expect("small");
            *sample = (20 - (place - 20).abs()) * 100;
        }
        BLOCK_SAMPLES
    }
}

struct Ear(Sender<i16>);

impl Speaker for Ear {
    fn play(&mut self, samples: &[i16; BLOCK_SAMPLES]) {
        let _ = self
            .0
            .send(samples.iter().map(|sample| sample.abs()).max().unwrap_or(0));
    }
}

fn line(end: End, speaks: bool) -> (Line<End>, Receiver<i16>) {
    let (heard, ear) = channel();
    let line = Line::start(end, (Checksum, Checksum), Voice(speaks), Ear(heard));
    (line.expect("it starts"), ear)
}

#[test]
fn both_sides_hear_each_other_and_silence_costs_as_much_as_speech() {
    let (one, other) = pair();
    let (written_by_one, written_by_other) = (Arc::clone(&one.written), Arc::clone(&other.written));
    let (first, first_hears) = line(one, true);
    let (second, second_hears) = line(other, false);
    let wait = Duration::from_secs(10);
    let loudest = (0..25)
        .map(|_| second_hears.recv_timeout(wait).expect("sound arrives"))
        .max();
    assert!(loudest > Some(1_000), "speech arrives: {loudest:?}");
    for _ in 0..25 {
        assert!(first_hears.recv_timeout(wait).expect("silence arrives too") < 100);
    }
    assert!(first.is_running() && second.is_running());
    drop(first);
    for written in [written_by_one, written_by_other] {
        let written = written.lock().unwrap();
        assert!(written.len() >= 25);
        assert!(written.iter().all(|(_, size)| *size == WIRE_FRAME));
    }
    assert!(second_hears.recv_timeout(wait).is_ok() || !second.is_running());
}

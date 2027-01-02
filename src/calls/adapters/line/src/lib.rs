// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Runs one call over a connection that the app opened through Tor (ADR-0069). One thread sends a frame every
//! 20 ms, with sound or silence, always of one size. Another plays what arrives. Either ends the call for both.

use alkanet_calls_core::{FRAME_MS, FrameReceiver, FrameSender, Pacer, Refused, WIRE_FRAME};
use alkanet_crypto_core::{FrameOpener, FrameSealer};
use alkanet_voice_core::BLOCK_SAMPLES;
use std::io::{self, Read, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// The connection of a call. Only the routes open it, through Tor; this crate never reaches the network.
pub trait Connection: Read + Write + Send + Sized + 'static {
    /// The same connection, for a second thread.
    ///
    /// # Errors
    /// If it cannot be shared.
    fn share(&self) -> io::Result<Self>;

    /// Closes it for both threads and both sides.
    fn close(&self);
}

/// Gives what the microphone heard since the last time, up to 20 ms.
pub trait Microphone: Send + 'static {
    /// Fills the start of `samples`, and says how many. The rest is sent as silence.
    fn take(&mut self, samples: &mut [i16; BLOCK_SAMPLES]) -> usize;
}

/// Plays 20 ms of the other side.
pub trait Speaker: Send + 'static {
    fn play(&mut self, samples: &[i16; BLOCK_SAMPLES]);
}

/// A running call. Dropping it hangs up.
pub struct Line<C: Connection> {
    stopped: Arc<AtomicBool>,
    connection: C,
    threads: Vec<JoinHandle<()>>,
}

impl<C: Connection> Line<C> {
    /// Starts sending and playing over `connection`, which already carries only frames.
    ///
    /// # Errors
    /// If the connection cannot be shared between the two threads.
    pub fn start(
        connection: C,
        (sealer, opener): (
            impl FrameSealer + Send + 'static,
            impl FrameOpener + Send + 'static,
        ),
        microphone: impl Microphone,
        speaker: impl Speaker,
    ) -> io::Result<Self> {
        let stopped = Arc::new(AtomicBool::new(false));
        let (writing, reading) = (connection.share()?, connection.share()?);
        let sending = {
            let stopped = Arc::clone(&stopped);
            thread::spawn(move || send(writing, FrameSender::new(sealer), microphone, &stopped))
        };
        let playing = {
            let stopped = Arc::clone(&stopped);
            thread::spawn(move || play(reading, FrameReceiver::new(opener), speaker, &stopped))
        };
        Ok(Self {
            stopped,
            connection,
            threads: vec![sending, playing],
        })
    }

    /// Whether the call still runs. It ends when the other side leaves or the connection breaks.
    #[must_use]
    pub fn is_running(&self) -> bool {
        !self.stopped.load(Ordering::Relaxed)
    }
}

impl<C: Connection> Drop for Line<C> {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Relaxed);
        self.connection.close();
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }
}

/// Sends every frame that is due, then waits a little. A late tick sends the missed frames at once.
fn send<S: FrameSealer>(
    mut connection: impl Connection,
    mut sender: FrameSender<S>,
    mut microphone: impl Microphone,
    stopped: &AtomicBool,
) {
    let start = Instant::now();
    let mut pacer = Pacer::new(0);
    while !stopped.load(Ordering::Relaxed) {
        let now = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);
        for _ in 0..pacer.due(now) {
            let mut samples = [0; BLOCK_SAMPLES];
            let heard = microphone.take(&mut samples).min(BLOCK_SAMPLES);
            let sent = sender.next(&samples[..heard]);
            if sent.is_none_or(|frame| connection.write_all(&frame).is_err()) {
                stopped.store(true, Ordering::Relaxed);
                return;
            }
        }
        thread::sleep(Duration::from_millis(FRAME_MS / 4));
    }
}

/// Plays each frame that opens and is newer than the last. Changed or old frames are dropped, never waited for.
fn play<O: FrameOpener>(
    mut connection: impl Connection,
    mut receiver: FrameReceiver<O>,
    mut speaker: impl Speaker,
    stopped: &AtomicBool,
) {
    let mut frame = [0; WIRE_FRAME];
    while !stopped.load(Ordering::Relaxed) && connection.read_exact(&mut frame).is_ok() {
        match receiver.receive(&frame) {
            Ok(samples) => speaker.play(&samples),
            Err(Refused::Old | Refused::Changed | Refused::Size) => {}
        }
    }
    stopped.store(true, Ordering::Relaxed);
}

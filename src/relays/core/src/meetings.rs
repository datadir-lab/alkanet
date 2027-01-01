// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Calls at a relay, see ADR-0062. Two connections with the same one-time token meet, and the relay copies
//! sealed frames of one size between them. It cannot read them, and it remembers no party.

use crate::protocol::Refusal;
use alloc::collections::BTreeMap;
use core::fmt;

/// Bytes of one frame of a call: a counter, 20 ms of sound and a tag. Every frame has this size.
pub const CALL_FRAME: usize = 188;
/// How long a token waits for the other side, in milliseconds: as long as a call may ring.
/// In milliseconds. Frames are counted over this long, so that a second of Tor holding them back does not end a call.
pub const PACE_WINDOW: u64 = 5_000;
pub const MEET_WAIT: u64 = 300_000;

/// Lets two connections meet once. The caller chose it at random and sent it inside the chat.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Token(pub [u8; 32]);

impl fmt::Debug for Token {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Token(..)")
    }
}

/// What a relay is willing to carry for calls.
#[derive(Clone, Copy, Debug)]
pub struct CallLimits {
    /// Calls that wait or run at once.
    pub calls: usize,
    /// The longest call in milliseconds.
    pub longest: u64,
    /// Frames that one side may send in a second, on average over [`PACE_WINDOW`]. The pace is 50; the rest allows
    /// for Tor, which can hold frames back and deliver them together.
    pub frames_per_second: u32,
}

impl Default for CallLimits {
    fn default() -> Self {
        Self {
            calls: 200,
            longest: 4 * 3_600_000,
            frames_per_second: 75,
        }
    }
}

/// One of the two connections of a call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leg {
    First,
    Second,
}

/// What happened to a connection that brought a token.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Joined {
    /// The first side. It waits for the other one, at most [`MEET_WAIT`].
    Waiting {
        meeting: u64,
    },
    /// The second side. Both may now send frames.
    Met {
        meeting: u64,
    },
    Refused(Refusal),
}

#[derive(Debug)]
struct Call {
    since: u64,
    /// Since when each leg counts frames, and how many.
    counts: [(u64, u32); 2],
}

/// The calls of a relay. Only in memory: nothing about them is written or logged.
#[derive(Debug, Default)]
pub struct Meetings {
    limits: CallLimits,
    /// Tokens that wait for their second side: the meeting and since when.
    waiting: BTreeMap<Token, (u64, u64)>,
    /// Tokens that were used, until they could no longer matter.
    used: BTreeMap<Token, u64>,
    running: BTreeMap<u64, Call>,
    next: u64,
}

impl Meetings {
    #[must_use]
    pub fn new(limits: CallLimits) -> Self {
        Self {
            limits,
            ..Self::default()
        }
    }

    /// A connection brings a token at `now`, in milliseconds.
    pub fn join(&mut self, token: Token, now: u64) -> Joined {
        self.forget(now);
        if self.used.contains_key(&token) {
            return Joined::Refused(Refusal::NoAccess);
        }
        if let Some((meeting, _)) = self.waiting.remove(&token) {
            let forget_at = now + self.limits.longest;
            self.used.insert(token, forget_at);
            let counts = [(now, 0); 2];
            self.running.insert(meeting, Call { since: now, counts });
            return Joined::Met { meeting };
        }
        if self.waiting.len() + self.running.len() >= self.limits.calls {
            return Joined::Refused(Refusal::Full);
        }
        let meeting = self.next;
        self.next += 1;
        self.waiting.insert(token, (meeting, now));
        Joined::Waiting { meeting }
    }

    /// Whether one leg may send this frame now. A refused frame ends the call: the app closes both legs.
    ///
    /// # Errors
    /// If the call does not run, the frame has another size, the leg goes too fast, or the call is too long.
    pub fn frame(&mut self, meeting: u64, leg: Leg, size: usize, now: u64) -> Result<(), Refusal> {
        let limits = self.limits;
        let call = self.running.get_mut(&meeting).ok_or(Refusal::NoAccess)?;
        if size != CALL_FRAME {
            return Err(Refusal::Malformed);
        }
        if now.saturating_sub(call.since) >= limits.longest {
            return Err(Refusal::Expired);
        }
        let (since, count) = &mut call.counts[usize::from(leg == Leg::Second)];
        if now.saturating_sub(*since) >= PACE_WINDOW {
            (*since, *count) = (now, 0);
        }
        *count += 1;
        let seconds = u32::try_from(PACE_WINDOW / 1_000).unwrap_or(u32::MAX);
        (*count <= limits.frames_per_second.saturating_mul(seconds))
            .then_some(())
            .ok_or(Refusal::Full)
    }

    /// Either side left, or a frame was refused. The call is forgotten.
    pub fn hang_up(&mut self, meeting: u64) {
        self.running.remove(&meeting);
        self.waiting.retain(|_, (waiting, _)| *waiting != meeting);
    }

    /// Whether the first side of this meeting still waits. After [`MEET_WAIT`] the app closes it as expired.
    #[must_use]
    pub fn is_waiting(&mut self, meeting: u64, now: u64) -> bool {
        self.forget(now);
        self.waiting
            .values()
            .any(|(waiting, _)| *waiting == meeting)
    }

    /// Expired tokens count as used, so that they never work again.
    fn forget(&mut self, now: u64) {
        let longest = self.limits.longest;
        let used = &mut self.used;
        self.waiting.retain(|token, (_, since)| {
            let waits = now.saturating_sub(*since) < MEET_WAIT;
            if !waits {
                used.insert(*token, *since + MEET_WAIT + longest);
            }
            waits
        });
        self.used.retain(|_, forget_at| now < *forget_at);
    }
}

// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Voice calls in a chat, see ADR-0069. Offers, answers and hang-ups travel as events. Only a confirmed contact
//! for whom the person allowed calls can ring, and ringing sends nothing back.

use crate::client::{Client, CommandError};
use crate::records::Part;
use crate::who::Standing;
use alkanet_calls_core::{CallId, Caller, Calling, RING_MS, Ringing, Running, Signal, admit};
use alkanet_crypto_core::{Identity, Moment, Sessions, Side};
use alkanet_envelope_core::Body;

/// Where the one call of this device stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// We rang, and the other side has not answered.
    Calling,
    /// The other side rings here.
    Ringing,
    /// Both sides talk.
    Running,
}

pub(crate) enum Step {
    Calling(Calling),
    Ringing(Ringing, u64),
    Running(Running),
}

/// The call with one contact.
pub(crate) struct Call {
    with: Identity,
    id: CallId,
    step: Step,
}

impl<S: Sessions> Client<S> {
    /// Allows calls with a confirmed contact, or turns them off. Nobody is told.
    ///
    /// # Errors
    /// If there is no such contact, or it is not confirmed.
    pub fn allow_calls(&mut self, with: Identity, on: bool) -> Result<(), CommandError> {
        let contact = self.contacts.get_mut(&with);
        let contact = contact.ok_or(CommandError::UnknownContact)?;
        if contact.standing(with) != Standing::Confirmed {
            return Err(CommandError::Unconfirmed);
        }
        contact.calls = on;
        self.unsaved.mark(Part::Contact(with));
        Ok(())
    }

    /// Rings a contact. The offer travels in the chat, with fresh secrets.
    ///
    /// # Errors
    /// If calls with them are off, another call rings or runs, or for the reasons of [`Client::write`].
    pub fn start_call(
        &mut self,
        with: Identity,
        mut moment: Moment<'_>,
    ) -> Result<(), CommandError> {
        self.check_open(with)?;
        let allowed = self
            .contacts
            .get(&with)
            .is_some_and(|contact| contact.calls);
        if !allowed || self.call.is_some() {
            return Err(CommandError::NotPossible);
        }
        let id = CallId(moment.bytes());
        let (calling, offer) = Calling::start(id, moment.bytes(), moment.bytes(), moment.now);
        self.send(with, Body::Call(offer.encode()), &mut moment)?;
        let step = Step::Calling(calling);
        self.call = Some(Call { with, id, step });
        Ok(())
    }

    /// Accepts the call that rings. The answer travels in the chat.
    ///
    /// # Errors
    /// If nothing rings, or for the reasons of [`Client::write`].
    pub fn accept_call(&mut self, mut moment: Moment<'_>) -> Result<(), CommandError> {
        let Some(Call {
            with,
            id,
            step: Step::Ringing(ringing, _),
        }) = self.call.take()
        else {
            return Err(CommandError::NotPossible);
        };
        let (running, answer) = ringing.accept(moment.bytes());
        self.send(with, Body::Call(answer.encode()), &mut moment)?;
        let step = Step::Running(running);
        self.call = Some(Call { with, id, step });
        Ok(())
    }

    /// Ends the call. A call that only rings here ends without a word, as if we were not there.
    ///
    /// # Errors
    /// For the reasons of [`Client::write`]. The call has ended anyway.
    pub fn hang_up(&mut self, mut moment: Moment<'_>) -> Result<(), CommandError> {
        let Some(call) = self.call.take() else {
            return Ok(());
        };
        if let Step::Ringing(ringing, _) = call.step {
            ringing.decline();
            return Ok(());
        }
        let signal = Signal::HangUp { id: call.id };
        self.send(call.with, Body::Call(signal.encode()), &mut moment)?;
        Ok(())
    }

    /// The call of this device, and with whom. A call that was not answered in time has ended.
    pub fn current_call(&mut self, moment: Moment<'_>) -> Option<(Identity, Phase)> {
        let now = moment.now;
        let over = match &self.call.as_ref()?.step {
            Step::Calling(calling) => calling.is_over(now),
            Step::Ringing(_, since) => now.saturating_sub(*since) >= RING_MS,
            Step::Running(_) => false,
        };
        if over {
            let _ = self.hang_up(moment);
            return None;
        }
        let call = self.call.as_ref()?;
        let phase = match call.step {
            Step::Calling(_) => Phase::Calling,
            Step::Ringing(..) => Phase::Ringing,
            Step::Running(_) => Phase::Running,
        };
        Some((call.with, phase))
    }

    /// The secrets and the meeting token of the running call, for its keys and the relay.
    #[must_use]
    pub fn running_call(&self) -> Option<&Running> {
        match &self.call.as_ref()?.step {
            Step::Running(running) => Some(running),
            _ => None,
        }
    }

    /// The relay where both sides of the running call meet: that of the one who was called, which both know.
    #[must_use]
    pub fn meeting_relay(&self) -> Option<&str> {
        let running = self.running_call()?;
        let with = self.call.as_ref()?.with;
        match running.side {
            Side::Caller => self
                .contacts
                .get(&with)
                .map(|contact| contact.destination.relay.as_str()),
            Side::Callee => Some(self.profile.relay.as_str()),
        }
    }

    /// A message about a call. `at` is the sender's time. Nothing is ever sent back from here.
    pub(crate) fn signalled(&mut self, from: Identity, bytes: &[u8], at: u64, now: u64) {
        let Ok(signal) = Signal::decode(bytes) else {
            return;
        };
        let caller = match self.contacts.get(&from) {
            Some(contact) if contact.standing(from) == Standing::Confirmed => Caller::Contact {
                calls_allowed: contact.calls && contact.check_agreed().is_ok(),
            },
            _ => Caller::Stranger,
        };
        let is_fresh = now.saturating_sub(at) < RING_MS;
        match (self.call.take(), &signal) {
            (None, Signal::Offer { id, .. }) if is_fresh => {
                self.call = admit(&signal, caller).map(|ringing| Call {
                    with: from,
                    id: *id,
                    step: Step::Ringing(ringing, now),
                });
            }
            (Some(call), Signal::Answer { id, .. }) if call.with == from && call.id == *id => {
                self.call = Some(match call.step {
                    Step::Calling(calling) => match calling.answered(&signal) {
                        Ok(running) => Call {
                            step: Step::Running(running),
                            ..call
                        },
                        Err(calling) => Call {
                            step: Step::Calling(calling),
                            ..call
                        },
                    },
                    step => Call { step, ..call },
                });
            }
            (Some(call), Signal::HangUp { id }) if call.with == from && call.id == *id => {}
            (call, _) => self.call = call,
        }
    }
}

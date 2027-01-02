// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! How the test bed puts devices into an account, until linking exists (spec about several devices, section 11).
//! It is a way into an account without the six digits, so only the feature `test-bed-devices` has it, which
//! only the tests of this crate turn on. `architecture-tests` fails if an app turns it on.

use crate::client::{Client, CommandError, Profile};
use crate::records::Part;
use alkanet_crypto_core::{AccountKey, Identity, Moment, PublicKey, Random, Sessions};
use alkanet_envelope_core::Between;
use alkanet_identity_core::{Device, NotAdded, NotRemoved, Own, Proof};
use alkanet_routes_core::Mode;

impl<S: Sessions> Client<S> {
    /// This device agrees to join `account`.
    pub fn join_request(&self, account: &PublicKey, random: &mut dyn Random) -> Device {
        let key = S::Key::create(random);
        Device::join(account, &self.sessions, &key, random)
    }

    /// The main device adds a device that agreed, and shows the new list to its contacts.
    ///
    /// # Errors
    /// See [`NotAdded`].
    pub fn add_device(&mut self, device: Device, mut moment: Moment<'_>) -> Result<(), NotAdded> {
        let before = self.own_listed();
        self.own.add(device, moment.again(), &self.sessions)?;
        self.show_new_list(&before, &mut moment);
        Ok(())
    }

    /// The main device removes another device, and shows the new list to its contacts and own devices, the
    /// removed one included. Until a contact has it, the removed device still gets what they write.
    ///
    /// # Errors
    /// See [`NotRemoved`].
    pub fn remove_device(
        &mut self,
        device: Identity,
        mut moment: Moment<'_>,
    ) -> Result<(), NotRemoved> {
        let before = self.own_listed();
        self.own.remove(device, moment.again())?;
        // What waited for it does not leave any more, but the new list does.
        if let Some(peer) = self.own_devices.get_mut(&device) {
            let me = self.sessions.identity();
            for (sealed, _) in core::mem::take(&mut peer.outbox).iter() {
                self.unsaved
                    .mark(Part::PeerOutgoing(me, device, sealed.number));
            }
        }
        self.show_new_list(&before, &mut moment);
        self.forget_keys(device);
        Ok(())
    }

    /// What another device needs to hold the account.
    pub const fn account_proof(&self) -> &Proof {
        self.own.proof()
    }

    /// A device that the main device added. It holds the account without its keys.
    ///
    /// # Errors
    /// If the list does not name this device, or names it as the main one.
    pub fn member(
        sessions: S,
        proof: Proof,
        profile: Profile,
        mode: Mode,
    ) -> Result<Self, CommandError> {
        let own = Own::member(proof, sessions.identity())?;
        Ok(Self::with(sessions, own, profile, mode))
    }

    /// Keys for another own device, handed over directly, as linking will. The higher identity offers.
    ///
    /// # Errors
    /// If keys cannot be made.
    pub fn offer_own_device(
        &mut self,
        to: Identity,
        mut moment: Moment<'_>,
    ) -> Result<Between, CommandError> {
        self.offered.insert(to);
        self.offer_device(to, &mut moment)
    }

    /// Takes what [`Client::offer_own_device`] gave, and answers through the relay.
    ///
    /// # Errors
    /// If the keys are not from a listed device of our account with a higher identity.
    pub fn take_own_offer(
        &mut self,
        offer: Between,
        mut moment: Moment<'_>,
    ) -> Result<(), CommandError> {
        let Between::Invite {
            relay,
            address,
            keys,
            ..
        } = offer
        else {
            return Err(CommandError::NotPossible);
        };
        let destination = crate::contact::Destination { relay, address };
        let account = self.own.id().clone();
        self.accept_device(&account, &keys, destination, &mut moment)
    }
}

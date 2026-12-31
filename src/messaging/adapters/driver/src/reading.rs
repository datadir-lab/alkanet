// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Reads pictures and recordings in the store, under the lock of the device, when they are shown, played,
//! forwarded or opened. See ADR-0054.

use crate::{Device, Shared};
use alkanet_crypto_core::{Identity, Sessions};
use alkanet_envelope_core::EventId;
use alkanet_messaging_core::{Client, CommandError, Message, Store};
use std::sync::{Arc, Weak};

/// Why something that opens once was not opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unopened {
    /// The client refused it. Nothing changed.
    Refused(CommandError),
    /// It could not be read, so nothing was erased.
    Unreadable,
}

/// Reads pictures and recordings from another thread, so that the screen does not wait for the disk. It holds
/// neither the client nor its keys: once the device is closed or locked, it reads nothing.
#[derive(Clone)]
pub struct Reader<S: Sessions + Send + 'static>(Weak<Shared<S>>);

impl<S: Sessions + Send + 'static> Reader<S> {
    /// All of a picture or a recording. `None` if it is not whole, cannot be read, or the device is gone.
    #[must_use]
    pub fn read(&self, with: Identity, of: EventId) -> Option<Vec<u8>> {
        let shared = self.0.upgrade()?;
        shared.act_with(|client, store, _| bytes(client, store, (with, of)))?
    }

    /// The picture that a contact gave us (ADR-0056). `None` if there is none, or the device is gone or locked.
    #[must_use]
    pub fn read_picture_of(&self, with: Identity) -> Option<Vec<u8>> {
        let shared = self.0.upgrade()?;
        shared.act_with(|client, store, _| client.picture_of(with)?.join(store).ok()?)?
    }

    /// Our own picture, and its version.
    #[must_use]
    pub fn own_picture(&self) -> Option<(Vec<u8>, u64)> {
        let shared = self.0.upgrade()?;
        let own =
            |client: &mut Client<S>| Some((client.picture()?.to_vec(), client.picture_version()));
        shared.act_with(|client, _, _| own(client))?
    }

    /// Makes a picture that the decoding program cleaned our own. Nobody is told.
    ///
    /// # Errors
    /// If it is not such a picture, or the device is gone.
    pub fn set_picture(&self, picture: Vec<u8>) -> Result<(), CommandError> {
        let shared = self.0.upgrade().ok_or(CommandError::NotPossible)?;
        let done = shared.act_with(|client, _, _| client.set_picture(Some(picture)));
        done.ok_or(CommandError::NotPossible)?
    }
}

fn bytes<S: Sessions>(
    client: &Client<S>,
    store: &mut dyn Store,
    (with, of): (Identity, EventId),
) -> Option<Vec<u8>> {
    client.reading(with, of)?.join(store).ok()?
}

impl<S: Sessions + Send + 'static> Device<S> {
    /// For reading pictures and recordings in another thread.
    #[must_use]
    pub fn reader(&self) -> Reader<S> {
        Reader(Arc::downgrade(&self.0))
    }

    /// Like [`Client::forward`]. A picture or a recording is read first, under the same lock.
    ///
    /// # Errors
    /// The same, and [`CommandError::NotPossible`] if it cannot be read.
    ///
    /// # Panics
    /// Never, because only dropping this removes the client.
    pub fn forward(&self, from: (Identity, EventId), to: &[Identity]) -> Result<(), CommandError> {
        let done = self.0.act_with(|client, store, moment| {
            let is_attachment = client.reading(from.0, from.1).is_some();
            let read = bytes(client, store, from);
            if is_attachment && read.is_none() {
                return Err(CommandError::NotPossible);
            }
            client.forward(from, to, read.as_deref(), moment)
        });
        done.expect("the client is here until the drop")
    }

    /// Like [`Client::open_once`], with its bytes. They are read first, and erased only if that worked, all
    /// under one lock (ADR-0046).
    ///
    /// # Errors
    /// If the client refuses it, or it cannot be read. Nothing is erased then.
    ///
    /// # Panics
    /// Never, because only dropping this removes the client.
    pub fn open_once(&self, with: Identity, of: EventId) -> Result<(Message, Vec<u8>), Unopened> {
        let done = self.0.act_with(|client, store, _| {
            let reading = client.reading(with, of);
            let read = reading.ok_or(Unopened::Refused(CommandError::NotPossible));
            let bytes = read?.join(store).ok().flatten();
            let bytes = bytes.ok_or(Unopened::Unreadable)?;
            let opened = client.open_once(with, of).map_err(Unopened::Refused)?;
            Ok((opened, bytes))
        });
        done.expect("the client is here until the drop")
    }
}

// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What the screens need from an app.

use crate::invites::Unused;
use crate::screen::Chat;
use alkanet_crypto_core::Identity;
use alkanet_envelope_core::Address;
use alkanet_messaging_core::{Compared, Names, Suggestion, Way};
use alkanet_routes_core::Mode;

/// The running client. Errors are sentences for people.
pub trait Backend {
    fn chats(&self) -> Vec<Chat>;

    /// Our own name.
    fn me(&self) -> String;

    /// The invites that nobody has used yet.
    fn invites(&self) -> Vec<Unused>;

    /// # Errors
    /// If keys cannot be created.
    fn invite(&mut self, name: &str) -> Result<String, String>;

    /// # Errors
    /// If the invite was used.
    fn withdraw(&mut self, invite: Address) -> Result<(), String>;

    /// Accepts someone who used our invite.
    ///
    /// # Errors
    /// If they are gone.
    fn allow(&mut self, with: Identity) -> Result<(), String>;

    /// # Errors
    /// If the invite is damaged or was used by us before.
    fn accept(&mut self, names: Names<'_>, invite: &str) -> Result<Identity, String>;

    /// # Errors
    /// If the text is too long, or the contact is unknown.
    fn write(&mut self, to: Identity, text: &str) -> Result<(), String>;

    /// The person has seen everything in this chat. Nobody is told.
    fn mark_read(&mut self, with: Identity);

    /// Our own code, for contacts to compare.
    ///
    /// # Errors
    /// If the code cannot be made.
    fn code(&self) -> Result<String, String>;

    /// Compares the code that a contact told us.
    ///
    /// # Errors
    /// If there is nothing to compare yet.
    fn compare(&mut self, with: Identity, code: &str, way: Way) -> Result<Compared, String>;

    /// Changes how messages with this contact travel.
    ///
    /// # Errors
    /// If the contact is unknown.
    fn set_mode(&mut self, contact: Identity, mode: Mode) -> Result<(), String>;

    /// Changes our own name, and tells nobody.
    fn rename(&mut self, name: &str);

    /// Tells one contact our name. Empty to say none.
    ///
    /// # Errors
    /// If the contact is unknown, or not accepted.
    fn tell_name(&mut self, with: Identity, name: &str) -> Result<(), String>;

    /// Introduces two contacts, with what each is told about the other. The first one is asked first.
    ///
    /// # Errors
    /// If one of them is unknown, or has not shown an account yet.
    fn introduce(&mut self, pair: [(Identity, &str); 2]) -> Result<(), String>;

    /// Agrees to meet someone whom a contact suggested. Returns who it is, if they agreed before.
    ///
    /// # Errors
    /// If the suggestion does not work any more.
    fn meet(
        &mut self,
        from: Identity,
        suggestion: &Suggestion,
        names: Names<'_>,
    ) -> Result<Option<Identity>, String>;

    /// Removes a suggestion, and tells nobody.
    fn ignore(&mut self, from: Identity, suggestion: &Suggestion);

    /// Chooses whether a contact is told that messages arrived.
    ///
    /// # Errors
    /// If the contact is unknown.
    fn set_receipts(&mut self, with: Identity, allowed: bool) -> Result<(), String>;

    /// Whether Tor was needed, and did not answer.
    fn is_tor_missing(&self) -> bool;

    /// Deletes the contact and the chat for good.
    ///
    /// # Errors
    /// If the contact is unknown.
    fn forget(&mut self, contact: Identity) -> Result<(), String>;

    /// Why changes cannot be saved at the moment, if they cannot.
    fn problem(&self) -> Option<String>;
}

/// What the first screen asked for. Without saved chats, all of it is new. Otherwise only the passphrase
/// matters.
pub struct Start<'a> {
    pub name: &'a str,
    pub relay: &'a str,
    pub passphrase: &'a str,
}

/// Why the chats were not opened, as a sentence for people.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Another passphrase could work.
    Passphrase(String),
    Other(String),
}

/// Opens the saved chats, or creates them.
pub type Connect = Box<dyn Fn(&Start<'_>) -> Result<Box<dyn Backend>, Refusal>>;

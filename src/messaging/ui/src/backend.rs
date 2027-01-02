// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What the screens need from an app.

use crate::calling::Calling;
use crate::changing::Changing;
use crate::chat_id::{Account, ChatId};
use crate::chats::Chat;
use crate::invites::Unused;
use crate::keychain::Unlocking;
use crate::locking::Locking;
use crate::noting::Noting;
use crate::opening::Opening;
use crate::pictures::Album;
use crate::public::Public;
use crate::relaying::Relaying;
use crate::searching::Wanted;
use crate::sound::Voice;
use alkanet_envelope_core::Address;
use alkanet_messaging_core::{Compared, Names, Suggestion, Way};
use alkanet_routes_core::Mode;

/// The running client. Errors are sentences for people.
pub trait Backend:
    Album + Calling + Changing + Locking + Noting + Opening + Relaying + Unlocking + Voice
{
    fn chats(&self) -> Vec<Chat>;

    /// Our own name in an account.
    fn name(&self, account: Account) -> String;

    /// The relay of our private account.
    fn relay(&self) -> String;

    /// Our public address, if there is one.
    fn public(&self) -> Option<Public>;

    /// Opens a public address, or replaces it. People whom we accept there learn this name. Empty for none. The relay
    /// only counts for the first address, because contacts would not find us at another one.
    ///
    /// # Errors
    /// If keys cannot be created.
    fn open_public(&mut self, name: &str, relay: &str) -> Result<(), String>;

    /// Gives up the public address. Contacts stay.
    fn close_public(&mut self);

    /// How many given-up public addresses the relay may still show. Without a public account, none.
    fn taking_down(&self) -> usize {
        0
    }

    /// People whom we look for at their public addresses.
    fn wanted(&self) -> Vec<Wanted>;

    /// Asks at a public address.
    ///
    /// # Errors
    /// If the address is damaged, or we know them already.
    fn ask(&mut self, names: Names<'_>, address: &str) -> Result<(), String>;

    fn stop_asking(&mut self, address: Address);

    /// The invites that nobody has used yet.
    fn invites(&self) -> Vec<Unused>;

    /// # Errors
    /// If keys cannot be created.
    fn invite(&mut self, name: &str) -> Result<String, String>;

    /// # Errors
    /// If the invite was used.
    fn withdraw(&mut self, invite: Address) -> Result<(), String>;

    /// Accepts someone who used our invite, or asked at our public address. Then `name` is what we call them.
    ///
    /// # Errors
    /// If they are gone.
    fn allow(&mut self, with: ChatId, name: Option<&str>) -> Result<(), String>;

    /// # Errors
    /// If the invite is damaged or was used by us before.
    fn accept(&mut self, names: Names<'_>, invite: &str) -> Result<ChatId, String>;

    /// # Errors
    /// If the text is too long, or the contact is unknown.
    fn write(&mut self, to: ChatId, text: &str) -> Result<(), String>;

    /// The person has seen everything in this chat. Nobody is told.
    fn mark_read(&mut self, with: ChatId);

    /// Our own code, for contacts of this account to compare.
    ///
    /// # Errors
    /// If the code cannot be made.
    fn code(&self, account: Account) -> Result<String, String>;

    /// Compares the code that a contact told us.
    ///
    /// # Errors
    /// If there is nothing to compare yet.
    fn compare(&mut self, with: ChatId, code: &str, way: Way) -> Result<Compared, String>;

    /// Changes how messages with this contact travel.
    ///
    /// # Errors
    /// If the contact is unknown.
    fn set_mode(&mut self, contact: ChatId, mode: Mode) -> Result<(), String>;

    /// Changes our own name, and tells nobody.
    fn rename(&mut self, name: &str);

    /// Tells one contact our name. Empty to say none.
    ///
    /// # Errors
    /// If the contact is unknown, or not accepted.
    fn tell_name(&mut self, with: ChatId, name: &str) -> Result<(), String>;

    /// Gives our picture in that account to one contact, or takes it back (ADR-0062).
    ///
    /// # Errors
    /// If there is no picture, or the contact is unknown, not accepted or blocked.
    fn give_picture(&mut self, with: ChatId, is_given: bool) -> Result<(), String>;

    /// Introduces two contacts, with what each is told about the other. The first one is asked first.
    ///
    /// # Errors
    /// If one of them is unknown, or has not shown an account yet.
    fn introduce(&mut self, pair: [(ChatId, &str); 2]) -> Result<(), String>;

    /// Agrees to meet someone whom a contact suggested. Returns who it is, if they agreed before.
    ///
    /// # Errors
    /// If the suggestion does not work any more.
    fn meet(
        &mut self,
        from: ChatId,
        suggestion: &Suggestion,
        names: Names<'_>,
    ) -> Result<Option<ChatId>, String>;

    /// Removes a suggestion, and tells nobody.
    fn ignore(&mut self, from: ChatId, suggestion: &Suggestion);

    /// Chooses whether a contact is told that messages arrived.
    ///
    /// # Errors
    /// If the contact is unknown.
    fn set_receipts(&mut self, with: ChatId, allowed: bool) -> Result<(), String>;

    /// Whether Tor was needed, and did not answer.
    fn is_tor_missing(&self) -> bool;

    /// Unblocks a chat whose account contradicted itself, after the person asked the contact in another way.
    ///
    /// # Errors
    /// If the contact is unknown, or not blocked by a contradiction.
    fn unblock(&mut self, contact: ChatId) -> Result<(), String>;

    /// Deletes the contact and the chat for good.
    ///
    /// # Errors
    /// If the contact is unknown.
    fn forget(&mut self, contact: ChatId) -> Result<(), String>;

    /// Why changes cannot be saved at the moment, if they cannot.
    fn problem(&self) -> Option<String>;
}

/// What the first screen asked for. Without saved chats, all of it is new. Otherwise only the passphrase
/// matters.
pub struct Start<'a> {
    pub name: &'a str,
    /// Empty when the account starts from an invite.
    pub relay: &'a str,
    pub passphrase: &'a str,
    /// An invite or a public address. The new account then uses its relay and asks its author at once. See
    /// ADR-0067.
    pub invite: Option<Joining<'a>>,
}

/// An invite or a public address that a new account starts from.
#[derive(Clone, Copy, Debug)]
pub struct Joining<'a> {
    pub invite: &'a str,
    /// What we call its author.
    pub inviter: &'a str,
}

/// Why the chats were not opened, as a sentence for people.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Another passphrase could work.
    Passphrase(String),
    /// The invite or address does not work, and nothing was created.
    Invite(String),
    Other(String),
}

/// Opens the saved chats, or creates them.
pub type Connect = Box<dyn Fn(&Start<'_>) -> Result<Box<dyn Backend>, Refusal>>;

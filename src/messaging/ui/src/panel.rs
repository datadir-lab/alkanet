// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The pages that the main area can show.

use crate::chat_id::ChatId;
use alkanet_envelope_core::EventId;
use alkanet_messaging_core::{Suggestion, Way};

/// What the main area shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Panel {
    #[default]
    Chat,
    /// Nothing, after a chat was closed.
    Away,
    /// The ways to start a chat, and the invites that were not used yet.
    New,
    /// The question who an invite is for.
    Invite,
    /// An invite that we made. It is also on the clipboard.
    NewInvite(String),
    /// The form to use an invite.
    UseInvite,
    /// The question how we talk to the open contact.
    HowToCheck,
    /// The codes to compare.
    Check(Way),
    /// The codes were different.
    Different(Way),
    Practice(crate::practising::Practice),
    /// Our own name, and who knows it.
    Me,
    /// The question to whom we introduce the open contact.
    Introduce,
    /// The names for introducing the open contact to this one.
    IntroduceTo(ChatId),
    /// The question whether to meet someone whom the open contact suggests.
    Meet(Suggestion),
    /// Our public address, or the question whether to open one.
    Public,
    /// The question whether to replace the public address.
    Replace,
    /// The question whether to give up the public address.
    GiveUp,
    /// Settings for the open contact.
    About,
    /// The question whether to delete the open chat.
    Delete,
    /// The question whether the person asked a blocked contact in another way, and unblocks the chat.
    Unblock,
    /// The question whether the open chat may go around Tor.
    Direct,
    /// A picture from the open chat.
    Picture(EventId),
    /// The question to whom this message is forwarded, and the answer so far.
    Forward(EventId, Vec<ChatId>),
    /// What can be seen only now.
    Once,
    /// The chosen picture, before it is sent to this chat.
    SendPicture(ChatId),
    /// The question which place is sent to this chat.
    Place(ChatId),
    /// The form for a new passphrase, and how its change goes.
    NewPassphrase,
    /// The passphrase that lets the keychain open the chats.
    SystemUnlock,
    /// Updates from everyone, and our own, see ADR-0066.
    Updates,
    /// The question who gets our updates.
    Audience,
}

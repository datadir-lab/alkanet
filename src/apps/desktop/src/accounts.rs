// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The chats and the public address of one account, for the screens.

use crate::errors::explain;
use crate::running::{Hosted, Running};
use alkanet_crypto_core::Identity;
use alkanet_messaging_core::{CommandError, Contact};
use alkanet_messaging_ui::{
    Account, Block, Chat, ChatId, Checked, Copies, Devices, Public, Visible,
};

/// In milliseconds.
pub const DAY: u64 = 24 * 3_600_000;

/// What we call everyone in this account.
pub fn names(device: &Hosted) -> Vec<String> {
    let name = |contact: &Contact| contact.name.clone();
    device.act(|client, _| client.contacts().values().map(name).collect())
}

/// `elsewhere` has the names in the other account, which strangers could use to mislead us.
/// Which devices seem to run twice. Our own have no names yet, so they get a short one from their identity.
fn copies(contact: &Contact) -> Copies {
    let short = |device: &Identity| format!("{:02x}{:02x}", device.0[1], device.0[2]);
    let block = [Block::Conflict, Block::Copy][usize::from(contact.is_copied())];
    let own = contact.own_copied().iter().map(short).collect();
    Copies { block, own }
}

pub fn chats(device: &Hosted, account: Account, elsewhere: &[String]) -> Vec<Chat> {
    let id = |with| ChatId { account, with };
    device.act(|client, mut moment| {
        let call = client.current_call(moment.again());
        let mut doubts = client.doubts_among(elsewhere);
        let contacts = client.contacts().iter();
        let chat = |(with, contact): (&Identity, &Contact)| Chat {
            with: id(*with),
            name: contact.name.clone(),
            claimed: contact.claimed.clone(),
            doubts: doubts.remove(with).unwrap_or_default(),
            messages: contact.visible(moment.now).cloned().collect(),
            unread: contact.unread(),
            minute: moment.now / 60_000,
            unreadable: contact.unreadable,
            standing: contact.standing(*with),
            asked: contact.asked,
            checked: contact.check.map(|check| Checked {
                way: check.way,
                days: moment.now.saturating_sub(check.at) / DAY,
            }),
            mode: contact.mode,
            receipts: contact.gets_receipts(),
            calls: contact.calls,
            call: call
                .filter(|(them, _)| them == with)
                .map(|(_, phase)| phase),
            labels: contact.labels,
            wishes: contact.wishes,
            told: contact.told.clone(),
            given_picture: contact.given_picture,
            portrait: contact.portrait,
            introduced_by: contact.introduced_by.map(id),
            suggestions: contact.suggestions.clone(),
            obstacle: client.obstacle(*with),
            lines: contact.lines.clone(),
            copies: copies(contact),
            devices: if contact.list_is_old(moment.now) {
                Devices::Old
            } else if contact.awaits_list() {
                Devices::Awaited
            } else {
                Devices::Known
            },
        };
        contacts.map(chat).collect()
    })
}

/// The public address of this account, if it has one, and whether people can find it.
pub fn public(device: &Hosted) -> Option<Public> {
    let open = device.act(|client, _| client.public_address())?;
    Some(Public {
        address: open.public.to_text(),
        visible: match open {
            _ if open.refused => Visible::Never,
            _ if open.too_large => Visible::TooLarge,
            _ if open.shown => Visible::Now,
            _ => Visible::Soon,
        },
    })
}

impl Running {
    /// The chats of both accounts. The sound of a call starts and ends with it first, so that a call
    /// whose sound cannot flow is already over in them.
    pub(crate) fn all_chats(&self) -> Vec<Chat> {
        let public = self.public.as_ref();
        self.call.follow(&self.private, public);
        let of_public = public.map_or_default(names);
        let mut all = chats(&self.private, Account::Private, &of_public);
        if let Some(public) = public {
            let of_private = names(&self.private);
            all.extend(chats(public, Account::Public, &of_private));
        }
        all
    }

    /// The device that holds this account.
    pub(crate) fn of(&self, account: Account) -> Result<&Hosted, String> {
        match account {
            Account::Private => Some(&self.private),
            Account::Public => self.public.as_ref(),
        }
        .ok_or_else(|| explain(CommandError::UnknownContact))
    }
}

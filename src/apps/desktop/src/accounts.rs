// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The chats and the public address of one account, for the screens.

use crate::errors::explain;
use crate::running::{Hosted, Running};
use alkanet_crypto_core::Identity;
use alkanet_messaging_core::{CommandError, Contact};
use alkanet_messaging_ui::{Account, Chat, ChatId, Checked, Devices, Public, Visible};

/// In milliseconds.
pub const DAY: u64 = 24 * 3_600_000;

/// What we call everyone in this account.
pub fn names(device: &Hosted) -> Vec<String> {
    let name = |contact: &Contact| contact.name.clone();
    device.act(|client, _| client.contacts().values().map(name).collect())
}

/// `elsewhere` has the names in the other account, which strangers could use to mislead us.
pub fn chats(device: &Hosted, account: Account, elsewhere: &[String]) -> Vec<Chat> {
    let id = |with| ChatId { account, with };
    device.act(|client, moment| {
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
            labels: contact.labels,
            wishes: contact.wishes,
            told: contact.told.clone(),
            given_picture: contact.given_picture,
            portrait: contact.portrait,
            introduced_by: contact.introduced_by.map(id),
            suggestions: contact.suggestions.clone(),
            obstacle: client.obstacle(*with),
            lines: contact.lines.clone(),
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
            _ if open.shown => Visible::Now,
            _ => Visible::Soon,
        },
    })
}

impl Running {
    /// The device that holds this account.
    pub(crate) fn of(&self, account: Account) -> Result<&Hosted, String> {
        match account {
            Account::Private => Some(&self.private),
            Account::Public => self.public.as_ref(),
        }
        .ok_or_else(|| explain(CommandError::UnknownContact))
    }
}

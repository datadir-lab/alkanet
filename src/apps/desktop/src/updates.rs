// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Updates for chosen contacts, which stay one day. See ADR-0056.

use crate::errors::explain;
use crate::running::Running;
use alkanet_envelope_core::EventId;
use alkanet_messaging_core::{CommandError, Message, Update};
use alkanet_messaging_ui::{Account, ChatId, Shown, Updating, tr};

/// Updates belong to the private account. A public address has no contacts to choose.
fn private(with: ChatId) -> Result<ChatId, String> {
    if with.account == Account::Private {
        Ok(with)
    } else {
        Err(explain(CommandError::UnknownContact))
    }
}

fn private_chat(with: alkanet_crypto_core::Identity) -> ChatId {
    ChatId {
        account: Account::Private,
        with,
    }
}

fn shown(update: Update, name: String, now: u64, picture: Option<(ChatId, Message)>) -> Shown {
    Shown {
        id: update.id,
        from: update.from.map(|with| ChatId {
            account: Account::Private,
            with,
        }),
        name,
        age: now.saturating_sub(update.at) / 60_000,
        left: update.ends_at.saturating_sub(now) / 60_000,
        picture,
        text: update.text,
        delivered: update.delivered,
        sent_to: update.sent_to,
    }
}

impl Updating for Running {
    fn updates(&self) -> Vec<Shown> {
        self.private.act(|client, moment| {
            let updates = client.updates(moment.now).into_iter();
            let named = updates.map(|update| {
                let contact = update.from.and_then(|from| client.contacts().get(&from));
                let name = contact.map_or_else(String::new, |contact| contact.name.clone());
                let (with, copy) = update.place;
                let chat = client.contacts().get(&with);
                let message = chat.and_then(|chat| chat.messages.iter().find(|one| one.id == copy));
                let picture = message
                    .filter(|message| message.attachment.is_some())
                    .map(|message| (private_chat(with), message.clone()));
                shown(update, name, moment.now, picture)
            });
            named.collect()
        })
    }

    fn audience(&self) -> Vec<ChatId> {
        let chosen = self.private.act(|client, _| client.chosen());
        let id = |with| ChatId {
            account: Account::Private,
            with,
        };
        chosen.into_iter().map(id).collect()
    }

    fn set_audience(&mut self, with: ChatId, chosen: bool) -> Result<(), String> {
        let with = private(with)?.with;
        let done = self.private.act(|client, _| client.choose(with, chosen));
        done.map_err(explain)
    }

    fn post(&mut self, text: &str) -> Result<(), String> {
        let posted = self.private.act(|client, moment| client.post(text, moment));
        posted.map(drop).map_err(explain)
    }

    fn post_chosen(&mut self) -> Result<(), String> {
        let encoded = self
            .chosen_bytes()
            .ok_or_else(|| tr!("picture.preparing").to_owned())?;
        let posted = self
            .private
            .act(|client, moment| client.post_picture(&encoded, moment));
        posted.map(drop).map_err(explain)
    }

    fn take_back_update(&mut self, id: EventId) -> Result<(), String> {
        let taken = self
            .private
            .act(|client, moment| client.take_back_update(id, moment));
        taken.map_err(explain)
    }

    fn hide_updates(&mut self, with: ChatId, hidden: bool) -> Result<(), String> {
        let with = private(with)?.with;
        let hidden = self
            .private
            .act(|client, _| client.hide_updates(with, hidden));
        hidden.map_err(explain)
    }
}

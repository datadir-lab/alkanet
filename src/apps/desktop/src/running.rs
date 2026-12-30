// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Runs the private account, and a second one if there is a public address. See ADR-0038.

use crate::errors::explain;
use crate::pictures::Pictures;
use crate::saved::{self, Opened, Store};
use crate::voice::Voices;
use crate::{Changed, Equipment, accounts, route};
use alkanet_crypto_signal::{SignalSessions, SystemRandom};
use alkanet_envelope_core::Address;
use alkanet_identity_core::{Invite, PublicAddress};
use alkanet_messaging_core::{
    Check, Client, CommandError, Compared, Message, Names, OpenInvite, Profile, Searched,
    Suggestion, Way,
};
use alkanet_messaging_driver::{Device, Surroundings};
use alkanet_messaging_ui::{Account, Backend, Chat, ChatId, Public, Unused, Visible, Wanted, tr};
use alkanet_routes_core::Mode;
use alkanet_routes_tor::Tor;
use std::sync::Arc;

pub type Hosted = Device<SignalSessions>;

pub struct Running {
    pub(crate) private: Hosted,
    public: Option<Hosted>,
    /// Starts a client in the background.
    host: Box<dyn Fn(Client<SignalSessions>, Store) -> Hosted>,
    /// Where the public account is saved.
    store: Store,
    tor: Arc<Tor>,
    pub(crate) pictures: Pictures,
    pub(crate) voices: Voices,
    /// What was erased, and is still looked at, with its bytes.
    pub(crate) opened: Option<(ChatId, Message, Arc<[u8]>)>,
}

/// Reads the bytes of a picture or a recording, in the thread that needs them (ADR-0054).
pub type Source = Box<dyn FnOnce() -> Option<Vec<u8>> + Send>;

impl Running {
    pub fn start(opened: Opened, tor: Arc<Tor>, equipment: Equipment, changed: &Changed) -> Self {
        let pictures = Pictures::start(equipment.helper, Arc::clone(changed));
        let voices = Voices::new(equipment.sounds, Arc::clone(changed));
        let changed = Arc::clone(changed);
        let used = Arc::clone(&tor);
        let host = move |client, store| {
            let (used, changed) = (Arc::clone(&used), Arc::clone(&changed));
            let surroundings = Surroundings {
                random: Box::new(SystemRandom),
                store: Box::new(store),
                routes: vec![Mode::Fast, Mode::Private],
                connection: Box::new(move |request| route::send(request, &used)),
                changed: Box::new(move || changed()),
            };
            Device::start(client, surroundings)
        };
        let ((private, private_store), (public, store)) = (opened.private, opened.public);
        Self {
            private: host(private, private_store),
            public: public.map(|client| host(client, store.clone())),
            host: Box::new(host),
            store,
            tor,
            pictures,
            voices,
            opened: None,
        }
    }

    pub(crate) fn of(&self, account: Account) -> Result<&Hosted, String> {
        match account {
            Account::Private => Some(&self.private),
            Account::Public => self.public.as_ref(),
        }
        .ok_or_else(|| explain(CommandError::UnknownContact))
    }

    /// Where the bytes of a picture or a recording come from. Nothing is read yet.
    pub(crate) fn source(&self, chat: ChatId, message: &Message) -> Option<Source> {
        if let Some((_, _, bytes)) = self
            .opened
            .as_ref()
            .filter(|(of, opened, _)| (*of, opened.id) == (chat, message.id))
        {
            let bytes = Arc::clone(bytes);
            return Some(Box::new(move || Some(bytes.to_vec())));
        }
        let reader = self.of(chat.account).ok()?.reader();
        let (with, of) = (chat.with, message.id);
        Some(Box::new(move || reader.read(with, of)))
    }
}

impl Backend for Running {
    fn chats(&self) -> Vec<Chat> {
        let public = self.public.as_ref();
        let of_public = public.map_or_default(accounts::names);
        let mut chats = accounts::chats(&self.private, Account::Private, &of_public);
        if let Some(public) = public {
            let of_private = accounts::names(&self.private);
            chats.extend(accounts::chats(public, Account::Public, &of_private));
        }
        chats
    }

    fn name(&self, account: Account) -> String {
        let name = |device: &Hosted| device.act(|client, _| client.profile().name.clone());
        self.of(account).map_or_default(name)
    }

    fn relay(&self) -> String {
        self.private.act(|client, _| client.profile().relay.clone())
    }

    fn public(&self) -> Option<Public> {
        let device = self.public.as_ref()?;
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

    fn open_public(&mut self, name: &str, relay: &str) -> Result<(), String> {
        let device = self.public.get_or_insert_with(|| {
            let (name, relay) = (name.to_owned(), relay.to_owned());
            let client = saved::create(Profile { name, relay });
            (self.host)(client, self.store.clone())
        });
        let opened = device.act(|client, moment| {
            client.rename(name);
            client.open_address(moment)
        });
        opened.map(drop).map_err(explain)
    }

    fn close_public(&mut self) {
        if let Some(device) = &self.public {
            device.act(|client, _| client.close_address());
        }
    }

    fn wanted(&self) -> Vec<Wanted> {
        let wanted = |search: Searched| Wanted {
            address: search.address,
            name: search.name,
            trouble: search.trouble,
        };
        let searches = self.private.act(|client, _| client.searches());
        searches.into_iter().map(wanted).collect()
    }

    fn ask(&mut self, names: Names<'_>, address: &str) -> Result<(), String> {
        let public = PublicAddress::from_text(address);
        let public = public.map_err(|_| tr!("error.bad-address").to_owned())?;
        let asked = self.private.act(|client, _| client.search(&public, names));
        asked.map_err(explain)
    }

    fn stop_asking(&mut self, address: Address) {
        self.private.act(|client, _| client.stop_search(address));
    }

    fn invites(&self) -> Vec<Unused> {
        self.private.act(|client, moment| {
            let unused = |invite: OpenInvite| Unused {
                address: invite.address,
                name: invite.name,
                days: invite
                    .expires_at
                    .saturating_sub(moment.now)
                    .div_ceil(accounts::DAY),
                spoiled: invite.spoiled,
            };
            client.open_invites().into_iter().map(unused).collect()
        })
    }

    fn withdraw(&mut self, invite: Address) -> Result<(), String> {
        let withdrawn = self.private.act(|client, _| client.withdraw(invite));
        withdrawn.map_err(explain)
    }

    fn allow(&mut self, with: ChatId, name: Option<&str>) -> Result<(), String> {
        let allowed = self.of(with.account)?.act(|client, moment| {
            if let Some(name) = name {
                client.name_contact(with.with, name)?;
            }
            client.allow(with.with, moment)
        });
        allowed.map_err(explain)
    }

    fn invite(&mut self, name: &str) -> Result<String, String> {
        let invite = self
            .private
            .act(|client, moment| client.invite(name, moment));
        let failed = |_| tr!("error.no-invite").to_owned();
        invite.map(|invite| invite.to_text()).map_err(failed)
    }

    fn accept(&mut self, names: Names<'_>, invite: &str) -> Result<ChatId, String> {
        let invite = Invite::from_text(invite);
        let invite = invite.map_err(|_| explain(CommandError::BadInvite))?;
        let accepted = self
            .private
            .act(|client, moment| client.accept(&invite, names, moment));
        let account = Account::Private;
        let chat = |with| ChatId { account, with };
        accepted.map(chat).map_err(explain)
    }

    fn write(&mut self, to: ChatId, text: &str) -> Result<(), String> {
        let device = self.of(to.account)?;
        let written = device.act(|client, moment| client.write(to.with, text, moment));
        written.map(drop).map_err(explain)
    }

    fn mark_read(&mut self, with: ChatId) {
        // Whoever is gone has nothing to read.
        if let Ok(device) = self.of(with.account) {
            let _ = device.act(|client, _| client.mark_read(with.with));
        }
    }

    fn code(&self, account: Account) -> Result<String, String> {
        let code = self.of(account)?.act(|client, _| client.code());
        code.map_err(|error| explain(error.into()))
    }

    fn compare(&mut self, with: ChatId, code: &str, way: Way) -> Result<Compared, String> {
        let compared = self.of(with.account)?.act(|client, moment| {
            let at = moment.now;
            client.compare(with.with, code, Check { way, at })
        });
        compared.map_err(explain)
    }

    fn set_mode(&mut self, contact: ChatId, mode: Mode) -> Result<(), String> {
        let device = self.of(contact.account)?;
        let changed = device.act(|client, _| client.set_mode(contact.with, mode));
        changed.map_err(explain)
    }

    fn rename(&mut self, name: &str) {
        self.private.act(|client, _| client.rename(name));
    }

    fn tell_name(&mut self, with: ChatId, name: &str) -> Result<(), String> {
        let device = self.of(with.account)?;
        let told = device.act(|client, moment| client.tell_name(with.with, name, moment));
        told.map_err(explain)
    }

    fn introduce(&mut self, pair: [(ChatId, &str); 2]) -> Result<(), String> {
        let account = pair[0].0.account;
        if pair[1].0.account != account {
            return Err(explain(CommandError::UnknownContact));
        }
        let pair = pair.map(|(chat, name)| (chat.with, name));
        let device = self.of(account)?;
        let asked = device.act(|client, moment| client.introduce(pair, moment));
        asked.map_err(explain)
    }

    fn meet(
        &mut self,
        from: ChatId,
        suggestion: &Suggestion,
        names: Names<'_>,
    ) -> Result<Option<ChatId>, String> {
        let which = (from.with, suggestion.number);
        let device = self.of(from.account)?;
        let met = device.act(|client, moment| client.meet(which, names, moment));
        let chat = |with| ChatId { with, ..from };
        met.map(|met| met.map(chat)).map_err(explain)
    }

    fn ignore(&mut self, from: ChatId, suggestion: &Suggestion) {
        if let Ok(device) = self.of(from.account) {
            device.act(|client, _| client.ignore(from.with, suggestion.number));
        }
    }

    fn set_receipts(&mut self, with: ChatId, allowed: bool) -> Result<(), String> {
        let device = self.of(with.account)?;
        let changed = device.act(|client, _| client.set_receipts(with.with, allowed));
        changed.map_err(explain)
    }

    fn is_tor_missing(&self) -> bool {
        !self.tor.is_running()
    }

    fn forget(&mut self, contact: ChatId) -> Result<(), String> {
        self.pictures.forget(contact);
        self.voices.forget(contact);
        self.opened.take_if(|(chat, _, _)| *chat == contact);
        let device = self.of(contact.account)?;
        let forgotten = device.act(|client, _| client.forget(contact.with));
        forgotten.map_err(explain)
    }

    fn problem(&self) -> Option<String> {
        let public = || self.public.as_ref()?.problem();
        let problem = self.private.problem().or_else(public);
        problem.map(|problem| problem.0)
    }
}

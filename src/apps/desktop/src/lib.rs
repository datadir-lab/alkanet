// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Connects the chat screens to a running client.

mod folder;
#[cfg(test)]
mod language_tests;
#[cfg(any(test, feature = "tools"))]
mod pretended;
mod route;
mod saved;
#[cfg(any(test, feature = "tools"))]
mod scenes;
#[cfg(test)]
mod warning_tests;

pub use folder::usual as usual_folder;

use alkanet_crypto_core::Identity;
use alkanet_crypto_signal::{SignalSessions, SystemRandom};
use alkanet_crypto_vault::MIN_PASSPHRASE;
use alkanet_envelope_core::Address;
use alkanet_identity_core::Invite;
use alkanet_messaging_core::{Check, CommandError, Compared, Names, OpenInvite, Suggestion, Way};
use alkanet_messaging_driver::{Device, Surroundings};
use alkanet_messaging_ui::{Backend, Chat, Checked, Refusal, Screen, Start, Unused, tr};
use alkanet_routes_core::Mode;
use alkanet_routes_tor::Tor;
use rune::{AppSpec, Tx};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

/// In milliseconds.
const DAY: u64 = 24 * 3_600_000;

/// Called when a chat may have changed.
pub type Changed = Arc<dyn Fn() + Send + Sync>;

struct Running {
    device: Device<SignalSessions>,
    tor: Arc<Tor>,
}

impl Backend for Running {
    fn chats(&self) -> Vec<Chat> {
        self.device.act(|client, moment| {
            let mut doubts = client.doubts();
            let contacts = client.contacts().iter();
            let chat = |(with, contact): (&Identity, &alkanet_messaging_core::Contact)| Chat {
                with: *with,
                name: contact.name.clone(),
                claimed: contact.claimed.clone(),
                doubts: doubts.remove(with).unwrap_or_default(),
                messages: contact.messages.clone(),
                unread: contact.unread(),
                minute: moment.now / 60_000,
                unreadable: contact.unreadable,
                standing: contact.standing(*with),
                checked: contact.check.map(|check| Checked {
                    way: check.way,
                    days: moment.now.saturating_sub(check.at) / DAY,
                }),
                mode: contact.mode,
                receipts: contact.gets_receipts(),
                told: contact.told.clone(),
                introduced_by: contact.introduced_by,
                suggestions: contact.suggestions.clone(),
                obstacle: client.obstacle(*with),
            };
            contacts.map(chat).collect()
        })
    }

    fn me(&self) -> String {
        self.device.act(|client, _| client.profile().name.clone())
    }

    fn invites(&self) -> Vec<Unused> {
        self.device.act(|client, moment| {
            let unused = |invite: OpenInvite| Unused {
                address: invite.address,
                name: invite.name,
                days: invite.expires_at.saturating_sub(moment.now).div_ceil(DAY),
                spoiled: invite.spoiled,
            };
            client.open_invites().into_iter().map(unused).collect()
        })
    }

    fn withdraw(&mut self, invite: Address) -> Result<(), String> {
        let withdrawn = self.device.act(|client, _| client.withdraw(invite));
        withdrawn.map_err(explain)
    }

    fn allow(&mut self, with: Identity) -> Result<(), String> {
        let allowed = self.device.act(|client, moment| client.allow(with, moment));
        allowed.map_err(explain)
    }

    fn invite(&mut self, name: &str) -> Result<String, String> {
        let invite = self
            .device
            .act(|client, moment| client.invite(name, moment));
        let failed = |_| tr!("error.no-invite").to_owned();
        invite.map(|invite| invite.to_text()).map_err(failed)
    }

    fn accept(&mut self, names: Names<'_>, invite: &str) -> Result<Identity, String> {
        let invite = Invite::from_text(invite);
        let invite = invite.map_err(|_| explain(CommandError::BadInvite))?;
        let accepted = self
            .device
            .act(|client, moment| client.accept(&invite, names, moment));
        accepted.map_err(explain)
    }

    fn write(&mut self, to: Identity, text: &str) -> Result<(), String> {
        let written = self
            .device
            .act(|client, moment| client.write(to, text, moment));
        written.map(drop).map_err(explain)
    }

    fn mark_read(&mut self, with: Identity) {
        // Whoever is gone has nothing to read.
        let _ = self.device.act(|client, _| client.mark_read(with));
    }

    fn code(&self) -> Result<String, String> {
        let code = self.device.act(|client, _| client.code());
        code.map_err(|error| explain(error.into()))
    }

    fn compare(&mut self, with: Identity, code: &str, way: Way) -> Result<Compared, String> {
        let compared = self.device.act(|client, moment| {
            let at = moment.now;
            client.compare(with, code, Check { way, at })
        });
        compared.map_err(explain)
    }

    fn set_mode(&mut self, contact: Identity, mode: Mode) -> Result<(), String> {
        let changed = self.device.act(|client, _| client.set_mode(contact, mode));
        changed.map_err(explain)
    }

    fn rename(&mut self, name: &str) {
        self.device.act(|client, _| client.rename(name));
    }

    fn tell_name(&mut self, with: Identity, name: &str) -> Result<(), String> {
        let told = self
            .device
            .act(|client, moment| client.tell_name(with, name, moment));
        told.map_err(explain)
    }

    fn introduce(&mut self, pair: [(Identity, &str); 2]) -> Result<(), String> {
        let asked = self
            .device
            .act(|client, moment| client.introduce(pair, moment));
        asked.map_err(explain)
    }

    fn meet(
        &mut self,
        from: Identity,
        suggestion: &Suggestion,
        names: Names<'_>,
    ) -> Result<Option<Identity>, String> {
        let which = (from, suggestion.number);
        let met = self
            .device
            .act(|client, moment| client.meet(which, names, moment));
        met.map_err(explain)
    }

    fn ignore(&mut self, from: Identity, suggestion: &Suggestion) {
        let number = suggestion.number;
        self.device.act(|client, _| client.ignore(from, number));
    }

    fn set_receipts(&mut self, with: Identity, allowed: bool) -> Result<(), String> {
        let changed = self
            .device
            .act(|client, _| client.set_receipts(with, allowed));
        changed.map_err(explain)
    }

    fn is_tor_missing(&self) -> bool {
        !self.tor.is_running()
    }

    fn forget(&mut self, contact: Identity) -> Result<(), String> {
        let forgotten = self.device.act(|client, _| client.forget(contact));
        forgotten.map_err(explain)
    }

    fn problem(&self) -> Option<String> {
        self.device.problem().map(|problem| problem.0)
    }
}

fn explain(error: CommandError) -> String {
    let sentence = match error {
        CommandError::UnknownContact => tr!("error.unknown-contact"),
        CommandError::AlreadyKnown => tr!("error.already-known"),
        CommandError::Expired => tr!("error.expired"),
        CommandError::UnknownInvite => tr!("error.unknown-invite"),
        CommandError::NotAllowed => tr!("error.not-allowed"),
        CommandError::NotAccepted => tr!("error.not-accepted"),
        CommandError::NotSeparate => tr!("error.not-separate"),
        CommandError::BadInvite => tr!("error.bad-invite"),
        CommandError::Unconfirmed => {
            tr!("check.too-early")
        }
        CommandError::Blocked => tr!("error.blocked"),
        CommandError::TooLong => tr!("error.too-long"),
        CommandError::Encryption(_) => tr!("error.encryption"),
    };
    sentence.to_owned()
}

/// A screen whose client uses a direct route, and saves everything in `folder`.
#[must_use]
pub fn screen(changed: Changed, folder: PathBuf) -> Screen {
    let locked = alkanet_messaging_disk::exists(&folder);
    let connect = move |start: &Start<'_>| -> Result<Box<dyn Backend>, Refusal> {
        let (disk, client) = saved::open(&folder, start)?;
        let changed = Arc::clone(&changed);
        let tor = Arc::new(route::tor(&folder));
        let used = Arc::clone(&tor);
        let surroundings = Surroundings {
            random: Box::new(SystemRandom),
            store: Box::new(disk),
            routes: vec![Mode::Fast, Mode::Private],
            connection: Box::new(move |request| route::send(request, &used)),
            changed: Box::new(move || changed()),
        };
        let device = Device::start(client, surroundings);
        Ok(Box::new(Running { device, tor }))
    };
    Screen::new(Box::new(connect), locked, MIN_PASSPHRASE)
}

/// Opens the window with the chats in `folder`, and returns when it is closed.
pub fn run(folder: PathBuf) {
    static WAKER: OnceLock<rune::Waker> = OnceLock::new();
    let changed = Arc::new(|| {
        if let Some(wake) = WAKER.get() {
            wake();
        }
    });
    alkanet_messaging_ui::words::use_system_language();
    AppSpec {
        setup: Some(|_, waker| {
            let _ = WAKER.set(waker);
        }),
        poll: Some(|screen: &mut Screen, _, _: &mut Tx| screen.refresh()),
        #[cfg(feature = "tools")]
        scenes: scenes::SCENES,
        min_size: Some((640.0, 420.0)),
        ..AppSpec::without_init(tr!("app.name"), (920.0, 620.0), alkanet_messaging_ui::view)
    }
    .with_state(screen(changed, folder))
    .on_focus(|screen: &mut Screen, focused, _| screen.set_focused(focused))
    .run();
}

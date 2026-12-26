// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Connects the chat screens to a running client.

mod folder;
mod saved;
#[cfg(feature = "tools")]
mod scenes;

pub use folder::usual as usual_folder;

use alkanet_crypto_core::Identity;
use alkanet_crypto_signal::{SignalSessions, SystemRandom};
use alkanet_identity_core::Invite;
use alkanet_messaging_core::{Client, CommandError};
use alkanet_messaging_driver::{Device, Surroundings};
use alkanet_messaging_ui::{Backend, Chat, Screen, Start};
use alkanet_relays_core::MAX_MESSAGE;
use alkanet_routes_core::Mode;
use rune::{AppSpec, Tx};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

/// Called when a chat may have changed.
pub type Changed = Arc<dyn Fn() + Send + Sync>;

struct Running(Device<SignalSessions>);

impl Backend for Running {
    fn chats(&self) -> Vec<Chat> {
        self.0.act(|client, _| {
            let contacts = client.contacts().iter();
            let chat = |(with, contact): (&Identity, &alkanet_messaging_core::Contact)| Chat {
                with: *with,
                name: contact.name.clone(),
                messages: contact.messages.clone(),
                unreadable: contact.unreadable,
                standing: contact.standing(*with),
            };
            contacts.map(chat).collect()
        })
    }

    fn invite(&mut self) -> Result<String, String> {
        let invite = self.0.act(Client::invite);
        let failed = |_| "The invite could not be created.".to_owned();
        invite.map(|invite| invite.to_text()).map_err(failed)
    }

    fn accept(&mut self, name: &str, invite: &str) -> Result<Identity, String> {
        let invite = Invite::from_text(invite);
        let invite = invite.map_err(|_| explain(CommandError::BadInvite))?;
        let accepted = self
            .0
            .act(|client, moment| client.accept(&invite, name, moment));
        accepted.map_err(explain)
    }

    fn write(&mut self, to: Identity, text: &str) -> Result<(), String> {
        let written = self.0.act(|client, moment| client.write(to, text, moment));
        written.map(drop).map_err(explain)
    }

    fn safety_number(&mut self, contact: Identity) -> Result<String, String> {
        let number = self.0.act(|client, _| client.safety_number(contact));
        number.map_err(explain)
    }

    fn forget(&mut self, contact: Identity) -> Result<(), String> {
        let forgotten = self.0.act(|client, _| client.forget(contact));
        forgotten.map_err(explain)
    }

    fn problem(&self) -> Option<String> {
        self.0.problem().map(|problem| problem.0)
    }
}

fn explain(error: CommandError) -> String {
    let sentence = match error {
        CommandError::UnknownContact => "This contact does not exist any more.",
        CommandError::AlreadyKnown => "You already have this contact, or this is your own invite.",
        CommandError::BadInvite => "This is not a complete invite. Please copy all of it again.",
        CommandError::Unconfirmed => {
            "You can compare numbers as soon as this person has been online and answered."
        }
        CommandError::Blocked => "This contact is blocked, so the message was not sent.",
        CommandError::TooLong => "This message is too long.",
        CommandError::Encryption(_) => "The message could not be encrypted, so it was not sent.",
    };
    sentence.to_owned()
}

/// A screen whose client uses a direct route, and saves everything in `folder`.
#[must_use]
pub fn screen(changed: Changed, folder: PathBuf) -> Screen {
    let locked = alkanet_messaging_disk::exists(&folder);
    let connect = move |start: &Start<'_>| -> Result<Box<dyn Backend>, String> {
        let (disk, client) = saved::open(&folder, start)?;
        let changed = Arc::clone(&changed);
        let surroundings = Surroundings {
            random: Box::new(SystemRandom),
            store: Box::new(disk),
            routes: vec![Mode::Fast],
            connection: Box::new(|request| {
                alkanet_routes_direct::ask(&request.relay, &request.bytes, MAX_MESSAGE).ok()
            }),
            changed: Box::new(move || changed()),
        };
        Ok(Box::new(Running(Device::start(client, surroundings))))
    };
    Screen::new(Box::new(connect), locked)
}

/// Opens the window with the chats in `folder`, and returns when it is closed.
pub fn run(folder: PathBuf) {
    static WAKER: OnceLock<rune::Waker> = OnceLock::new();
    let changed = Arc::new(|| {
        if let Some(wake) = WAKER.get() {
            wake();
        }
    });
    AppSpec {
        setup: Some(|_, waker| {
            let _ = WAKER.set(waker);
        }),
        poll: Some(|screen: &mut Screen, _, _: &mut Tx| screen.refresh()),
        #[cfg(feature = "tools")]
        scenes: scenes::SCENES,
        min_size: Some((640.0, 420.0)),
        ..AppSpec::without_init("Alkanet", (920.0, 620.0), alkanet_messaging_ui::view)
    }
    .with_state(screen(changed, folder))
    .run();
}

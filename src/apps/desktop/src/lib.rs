// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Connects the chat screens to a running client.

#[cfg(feature = "tools")]
mod scenes;

use alkanet_crypto_core::Identity;
use alkanet_crypto_signal::{SignalSessions, SystemRandom};
use alkanet_identity_core::Invite;
use alkanet_messaging_core::{Client, CommandError, Profile};
use alkanet_messaging_driver::{Device, Nowhere, Surroundings};
use alkanet_messaging_ui::{Backend, Chat, Screen};
use alkanet_relays_core::MAX_MESSAGE;
use alkanet_routes_core::Mode;
use rune::{AppSpec, Tx};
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

    fn safety_number(&self, contact: Identity) -> Option<String> {
        self.0.act(|client, _| client.safety_number(contact)).ok()
    }
}

fn explain(error: CommandError) -> String {
    let sentence = match error {
        CommandError::UnknownContact => "This contact does not exist any more.",
        CommandError::AlreadyKnown => "You already have this contact, or this is your own invite.",
        CommandError::BadInvite => "This is not a complete invite. Please copy all of it again.",
        CommandError::TooLong => "This message is too long.",
        CommandError::Encryption(_) => "The message could not be encrypted, so it was not sent.",
    };
    sentence.to_owned()
}

/// A screen whose client uses a direct route.
#[must_use]
pub fn screen(changed: Changed) -> Screen {
    Screen::new(Box::new(move |name, relay| {
        let profile = Profile {
            name: name.to_owned(),
            relay: relay.to_owned(),
        };
        let sessions = SignalSessions::new(&mut SystemRandom);
        let changed = Arc::clone(&changed);
        let device = Device::start(
            Client::new(sessions, profile, Mode::Fast),
            Surroundings {
                random: Box::new(SystemRandom),
                store: Box::new(Nowhere),
                routes: vec![Mode::Fast],
                connection: Box::new(|request| {
                    alkanet_routes_direct::ask(&request.relay, &request.bytes, MAX_MESSAGE).ok()
                }),
                changed: Box::new(move || changed()),
            },
        );
        Ok(Box::new(Running(device)))
    }))
}

/// Opens the window, and returns when it is closed.
pub fn run() {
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
    .with_state(screen(changed))
    .run();
}

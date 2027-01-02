// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Every field of every form, and what it says about itself. See ADR-0035.

use crate::screen::Panel;
use crate::{Screen, introducing, tr};
use rune::{SecretInput, TextEdit};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    Name,
    Relay,
    Passphrase,
    Repeated,
    /// The passphrase in use, before a new one.
    Current,
    Guest,
    Contact,
    Invite,
    Own,
    First,
    Second,
    Code,
    /// The code of the pretend person in a practice. It never reaches a real check.
    PracticeCode,
    PublicName,
    Search,
    Spot,
    Position,
    Update,
}

/// What a field says about itself. Empty texts are not shown.
pub struct Words {
    pub label: String,
    /// Always visible, for what everyone needs.
    pub hint: String,
    /// Inside the empty field. It disappears while typing, so it must not be needed.
    pub example: &'static str,
    /// Behind the question mark, for what only some people need.
    pub tip: &'static str,
}

impl Input {
    pub const ALL: [Self; 18] = [
        Self::Name,
        Self::Relay,
        Self::Passphrase,
        Self::Repeated,
        Self::Current,
        Self::Guest,
        Self::Contact,
        Self::Invite,
        Self::Own,
        Self::First,
        Self::Second,
        Self::Code,
        Self::PracticeCode,
        Self::PublicName,
        Self::Search,
        Self::Spot,
        Self::Position,
        Self::Update,
    ];

    /// Finds the field on the screen.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Relay => "relay",
            Self::Passphrase => "passphrase",
            Self::Repeated => "repeated",
            Self::Current => "current-passphrase",
            Self::Guest => "guest-name",
            Self::Contact => "contact-name",
            Self::Invite => "invite-field",
            Self::Own => "own-name",
            Self::First => "first-name",
            Self::Second => "second-name",
            Self::Code => "their-code",
            Self::PracticeCode => "practice-code",
            Self::PublicName => "public-name",
            Self::Search => "search",
            Self::Spot => "spot",
            Self::Position => "position",
            Self::Update => "update-text",
        }
    }

    pub(crate) const fn is_secret(self) -> bool {
        matches!(self, Self::Passphrase | Self::Repeated | Self::Current)
    }

    pub(crate) fn words(self, screen: &Screen) -> Words {
        let hint = match self {
            Self::Name => tr!("name.hint"),
            Self::Relay => tr!("relay.hint"),
            Self::Guest => tr!("guest.hint"),
            Self::Contact => tr!("contact.hint"),
            Self::Invite => tr!("invite-text.hint"),
            Self::Own => tr!("own.hint"),
            Self::First | Self::Second => tr!("introduce.hint"),
            Self::PublicName => tr!("public.name.hint"),
            Self::Spot => tr!("spot.hint"),
            Self::Position => tr!("position.hint"),
            Self::Update => tr!("update-text.hint"),
            Self::PracticeCode => tr!("practice.code.hint"),
            Self::Passphrase | Self::Repeated | Self::Current | Self::Code | Self::Search => "",
        };
        let hint = if self == Self::Passphrase && screen.asks_new() {
            tr!("passphrase.hint", count = screen.shortest)
        } else {
            hint.to_owned()
        };
        Words {
            label: self.label(screen),
            hint,
            example: match self {
                Self::Relay => tr!("relay.example"),
                Self::Invite => tr!("invite-text.example"),
                Self::Position => tr!("position.example"),
                Self::Update => tr!("update-text.example"),
                _ => "",
            },
            tip: match self {
                Self::Relay => tr!("relay.tip"),
                Self::Passphrase if screen.asks_new() => tr!("passphrase.tip"),
                Self::Own => tr!("own.tip"),
                Self::Position => tr!("position.tip"),
                Self::Update => tr!("update-text.tip"),
                _ => "",
            },
        }
    }

    fn label(self, screen: &Screen) -> String {
        let label = match self {
            Self::Name => tr!("name.label"),
            Self::Relay => tr!("relay.label"),
            Self::Passphrase if screen.panel == Panel::NewPassphrase => tr!("change.new"),
            Self::Passphrase => tr!("passphrase.label"),
            Self::Current => tr!("change.current"),
            Self::Repeated => tr!("repeated.label"),
            Self::Guest => tr!("guest.label"),
            // On the first screen, the only person to name is whoever sent the invite.
            Self::Contact if !screen.is_connected() => tr!("inviter.label"),
            Self::Contact => tr!("contact.label"),
            Self::Invite => tr!("invite-text.label"),
            Self::Own => tr!("own.label"),
            Self::First | Self::Second => return introducing::label(screen, self == Self::First),
            Self::Code => tr!("code.label"),
            Self::PracticeCode => return tr!("practice.code.label", name = tr!("practice.name")),
            Self::PublicName => tr!("public.name"),
            Self::Search => tr!("find.label"),
            Self::Spot => tr!("spot.label"),
            Self::Position => tr!("position.label"),
            Self::Update => tr!("update-text.label"),
        };
        label.to_owned()
    }
}

impl Screen {
    pub(crate) const fn text_mut(&mut self, input: Input) -> &mut TextEdit {
        match input {
            Input::Name => &mut self.name,
            Input::Relay => &mut self.relay,
            Input::Guest => &mut self.guest_name,
            Input::Contact => &mut self.contact_name,
            Input::Invite => &mut self.invite,
            Input::Own => &mut self.own_name,
            Input::PublicName => &mut self.public_name,
            Input::Search => &mut self.finding.text,
            Input::Spot => &mut self.sharing.spot,
            Input::Position => &mut self.sharing.position,
            Input::Update => &mut self.sharing.posting.text,
            Input::First => &mut self.first_name,
            Input::Second => &mut self.second_name,
            Input::PracticeCode => &mut self.practice_code,
            // Secrets have their own kind of field, and never get here.
            Input::Code | Input::Passphrase | Input::Repeated | Input::Current => &mut self.code,
        }
    }

    pub(crate) const fn text(&self, input: Input) -> &TextEdit {
        match input {
            Input::Name => &self.name,
            Input::Relay => &self.relay,
            Input::Guest => &self.guest_name,
            Input::Contact => &self.contact_name,
            Input::Invite => &self.invite,
            Input::Own => &self.own_name,
            Input::PublicName => &self.public_name,
            Input::Search => &self.finding.text,
            Input::Spot => &self.sharing.spot,
            Input::Position => &self.sharing.position,
            Input::Update => &self.sharing.posting.text,
            Input::First => &self.first_name,
            Input::Second => &self.second_name,
            Input::PracticeCode => &self.practice_code,
            Input::Code | Input::Passphrase | Input::Repeated | Input::Current => &self.code,
        }
    }

    pub(crate) const fn secret_mut(&mut self, input: Input) -> &mut SecretInput {
        match input {
            Input::Repeated => &mut self.repeated,
            Input::Current => &mut self.current,
            _ => &mut self.passphrase,
        }
    }

    pub(crate) const fn secret(&self, input: Input) -> &SecretInput {
        match input {
            Input::Repeated => &self.repeated,
            Input::Current => &self.current,
            _ => &self.passphrase,
        }
    }
}

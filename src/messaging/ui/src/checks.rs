// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What is wrong with a field. Nothing is wrong before the first try, and a problem goes away as soon as it is
//! fixed. See ADR-0035.

use crate::backend::Backend;
use crate::fields::focus;
use crate::inputs::Input;
use crate::{Screen, tr};
use alkanet_envelope_core::Position;
use rune::Tx;

/// What the app said about the content of a field.
pub struct Refused {
    input: Input,
    problem: String,
    /// The content at that time. The problem disappears when it changes.
    content: String,
}

impl Screen {
    /// Runs an action, and shows what went wrong. What the person typed stays.
    pub(crate) fn attempt<T>(
        &mut self,
        action: impl FnOnce(&mut dyn Backend) -> Result<T, String>,
    ) -> Option<T> {
        let backend = self.backend.as_mut()?;
        action(backend.as_mut())
            .map_err(|problem| self.problem = Some(problem))
            .ok()
    }

    /// What to show below a field.
    #[must_use]
    pub fn problem_of(&self, input: Input) -> Option<String> {
        if !self.tried {
            return None;
        }
        let refused = self.refused.as_ref();
        let refused = refused
            .filter(|refused| refused.input == input && refused.content == self.content(input));
        self.missing(input)
            .or_else(|| refused.map(|refused| refused.problem.clone()))
    }

    /// Whether these fields can be used. If not, their problems are shown, and the first gets the focus.
    pub(crate) fn are_complete(&mut self, inputs: &[Input], tx: &mut Tx) -> bool {
        self.tried = true;
        self.problem = None;
        self.refused = None;
        let wrong = inputs.iter().find(|input| self.missing(**input).is_some());
        if let Some(input) = wrong {
            focus(tx, *input);
        }
        wrong.is_none()
    }

    /// Shows below a field why the app did not take it.
    pub(crate) fn refuse(&mut self, input: Input, problem: String, tx: &mut Tx) {
        self.refuse_quietly(input, problem);
        focus(tx, input);
    }

    /// The same without moving the focus, for an answer that came later.
    pub(crate) fn refuse_quietly(&mut self, input: Input, problem: String) {
        self.tried = true;
        let content = self.content(input);
        self.refused = Some(Refused {
            input,
            problem,
            content,
        });
    }

    /// Whether the passphrase field asks for a new one.
    pub(crate) fn asks_new(&self) -> bool {
        !self.locked || self.panel == crate::Panel::NewPassphrase
    }

    fn missing(&self, input: Input) -> Option<String> {
        let is_empty = match input {
            Input::Passphrase | Input::Repeated | Input::Current => self.secret(input).is_empty(),
            _ => self.text(input).text.trim().is_empty(),
        };
        let empty = match input {
            Input::Name => tr!("name.missing"),
            Input::Relay => tr!("relay.missing"),
            Input::Passphrase | Input::Current => tr!("passphrase.missing"),
            Input::Repeated => tr!("repeated.missing"),
            Input::Guest => tr!("guest.missing"),
            Input::Contact => tr!("contact.missing"),
            Input::Invite => tr!("invite-text.missing"),
            Input::Code | Input::PracticeCode => tr!("code.incomplete"),
            Input::First | Input::Second => tr!("introduce.missing"),
            Input::Position => tr!("position.missing"),
            Input::Update => tr!("update-text.missing"),
            Input::Own | Input::PublicName | Input::Search | Input::Spot => return None,
        };
        if is_empty {
            Some(empty.to_owned())
        } else {
            self.unusable(input)
        }
    }

    /// What is wrong with a field that has content.
    fn unusable(&self, input: Input) -> Option<String> {
        match input {
            Input::Relay => {
                let is_complete = alkanet_routes_core::key(self.relay.text.trim()).is_some();
                (!is_complete).then(|| tr!("relay.incomplete").to_owned())
            }
            Input::Position => Position::read(&self.sharing.position.text)
                .is_none()
                .then(|| tr!("position.wrong").to_owned()),
            Input::Passphrase if self.asks_new() => {
                let length = |passphrase: &str| passphrase.chars().count();
                let is_long = self.passphrase.expose_secret(length) >= self.shortest;
                (!is_long).then(|| tr!("passphrase.short", count = self.shortest))
            }
            Input::Repeated => {
                let is_same = self.passphrase.ct_eq(&self.repeated);
                (!is_same).then(|| tr!("repeated.different").to_owned())
            }
            _ => None,
        }
    }

    /// Never contains a passphrase, only how often it was changed.
    fn content(&self, input: Input) -> String {
        match input {
            Input::Passphrase | Input::Repeated | Input::Current => {
                self.secret(input).revision().to_string()
            }
            _ => self.text(input).text.clone(),
        }
    }
}

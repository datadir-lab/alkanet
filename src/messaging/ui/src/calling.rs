// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Voice calls, see ADR-0069. A call shows above the messages, and the microphone sign shows while it is on.

use crate::chat_id::ChatId;
use crate::chats::Chat;
use crate::parts::{accent, button, note, quiet_button, section, warning};
use crate::screen::Screen;
use crate::signs::{MICROPHONE, sign};
use crate::tr;
use alkanet_messaging_core::{Phase, Standing};
use rune::tok::{Theme, type_};
use rune::{El, hairline, row, text};

/// What the screens need to ring, answer and end calls.
pub trait Calling {
    /// Allows calls with a confirmed contact, or turns them off. Nobody is told.
    ///
    /// # Errors
    /// If the contact is unknown or not confirmed.
    fn allow_calls(&mut self, with: ChatId, on: bool) -> Result<(), String>;

    /// Rings a contact, only through Tor.
    ///
    /// # Errors
    /// If calls with them are off, another call rings or runs, or Tor cannot be reached.
    fn start_call(&mut self, with: ChatId) -> Result<(), String>;

    /// Accepts the call that rings from this contact. Only then is the microphone on.
    ///
    /// # Errors
    /// If nothing rings any more.
    fn accept_call(&mut self, with: ChatId) -> Result<(), String>;

    /// Ends or declines the call with this contact. Declining tells them nothing.
    fn hang_up(&mut self, with: ChatId);

    /// Why the last call ended by itself, because its sound could not flow. Each reason is given once.
    fn call_ended(&mut self) -> Option<String>;
}

impl Screen {
    fn allow_calls(&mut self, on: bool) {
        let Some(with) = self.open else {
            return;
        };
        self.attempt(|backend| backend.allow_calls(with, on));
        self.refresh();
    }

    /// Rings the open chat. A call never takes a weaker route: without Tor it does not start.
    pub fn call(&mut self) {
        let Some(with) = self.open else {
            return;
        };
        if self.tor_missing {
            self.problem = Some(tr!("call.no-tor").to_owned());
            return;
        }
        self.problem = None;
        self.attempt(|backend| backend.start_call(with));
        self.refresh();
    }

    fn accept_call(&mut self) {
        let Some(with) = self.open else {
            return;
        };
        self.attempt(|backend| backend.accept_call(with));
        self.refresh();
    }

    fn end_call(&mut self) {
        if let (Some(with), Some(backend)) = (self.open, &mut self.backend) {
            backend.hang_up(with);
        }
        self.refresh();
    }
}

/// The call with this contact, or the button to start one. Nothing if calls are off.
pub fn bar(area: El, chat: &Chat, theme: &Theme) -> El {
    let name = &chat.name;
    let bar = row().w_full().px(16.0).py(8.0).gap(8.0).center_y();
    let bar = match chat.call {
        None if chat.calls && chat.standing == Standing::Confirmed => {
            let start = quiet_button("call", tr!("call.start"), theme).on_press(Screen::call);
            bar.child(row().grow(1.0)).child(start)
        }
        None => return area,
        Some(Phase::Calling) => bar
            .child(words(tr!("call.calling", name = name), theme).key("calling"))
            .child(hang_up(theme)),
        Some(Phase::Ringing) => {
            let accept = button("accept-call", tr!("call.accept")).on_press(Screen::accept_call);
            let decline = quiet_button("decline-call", tr!("call.decline"), theme);
            bar.child(words(tr!("call.ringing", name = name), theme).key("ringing"))
                .child(decline.on_press(Screen::end_call))
                .child(accept)
        }
        Some(Phase::Running) => bar
            .child(sign(&MICROPHONE, 18.0, accent()).key("microphone-on"))
            .child(words(tr!("call.running", name = name), theme).key("running"))
            .child(hang_up(theme)),
    };
    area.child(bar).child(hairline(theme.card_border))
}

fn words(content: String, theme: &Theme) -> El {
    text(content)
        .font(type_::BODY.lh(19.0))
        .color(theme.text)
        .grow(1.0)
        .min_w(0.0)
        .wrap()
}

fn hang_up(theme: &Theme) -> El {
    quiet_button("hang-up", tr!("call.hang-up"), theme).on_press(Screen::end_call)
}

/// The switch for calls with one contact, and what a call shows to whom.
pub fn switch(chat: &Chat, theme: &Theme) -> El {
    let name = &chat.name;
    let area = section(tr!("about.calls"), theme);
    if chat.standing != Standing::Confirmed {
        return area.child(note(tr!("about.calls.unconfirmed", name = name), theme));
    }
    let (explanation, label) = if chat.calls {
        (tr!("about.calls.on", name = name), tr!("about.calls.stop"))
    } else {
        (
            tr!("about.calls.off", name = name),
            tr!("about.calls.start"),
        )
    };
    let on = !chat.calls;
    let change = quiet_button("calls", label, theme);
    let change = change.on_press(move |screen: &mut Screen| screen.allow_calls(on));
    area.child(note(explanation, theme).key("calls-state"))
        .child(warning(tr!("about.calls.warning", name = name)).key("calls-warning"))
        .child(row().child(change))
}

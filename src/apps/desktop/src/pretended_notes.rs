// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Answers and reactions in pretended chats.

use crate::pretended::{AGES, NOW, Pretended};
use alkanet_envelope_core::{EventId, Life};
use alkanet_messaging_core::Change as ListChange;
use alkanet_messaging_core::Given;
use alkanet_messaging_core::{
    Habits, Label, Labels, Line, Message, Notes, Origin, Pause, Standing, Wishes,
};
use alkanet_messaging_ui::{
    Block, Change, Changing, Chat, ChatId, Copies, Locking, Noting, Opening, Refusal, SystemUnlock,
    Unlocking,
};

/// The chat with Omar has things that open once.
pub fn notes(chat: u8, index: u8) -> Notes {
    let nothing = Notes::default();
    match index {
        _ if chat == 5 => Notes {
            is_once: index > 0,
            ..nothing
        },
        2 => Notes {
            origin: Origin::Forwarded,
            ..nothing
        },
        1 => Notes {
            theirs: "❤️".to_owned(),
            ..nothing
        },
        5 => Notes {
            answers: Some(EventId([2; 16])),
            changed_at: 1,
            is_starred: true,
            ..nothing
        },
        _ => nothing,
    }
}

/// The labels of the chat with this number.
pub fn labels(chat: u8) -> Labels {
    let nothing = Labels::default();
    match chat {
        2 => nothing.with(Label::Pinned, true),
        3 => nothing.with(Label::Muted, true),
        6 => nothing.with(Label::Archived, true),
        _ => nothing,
    }
}

/// Only the first chat has a time.
pub fn wishes(chat: u8) -> Wishes {
    Wishes {
        ours: (chat == 1).then_some(Life::Week),
        ..Wishes::default()
    }
}

impl Noting for Pretended {
    fn reply(&mut self, _: ChatId, _: EventId, _: &str) -> Result<(), String> {
        Ok(())
    }

    fn react(&mut self, _: ChatId, _: EventId, _: &str) -> Result<(), String> {
        Ok(())
    }

    fn change(&mut self, _: ChatId, _: EventId, _: &str) -> Result<(), String> {
        Ok(())
    }

    fn take_back(&mut self, _: ChatId, _: EventId) -> Result<(), String> {
        Ok(())
    }

    fn delete_message(&mut self, _: ChatId, _: EventId) -> Result<(), String> {
        Ok(())
    }

    fn star(&mut self, _: ChatId, _: EventId, _: bool) -> Result<(), String> {
        Ok(())
    }

    fn label(&mut self, _: ChatId, _: Label, _: bool) -> Result<(), String> {
        Ok(())
    }

    fn forward(&mut self, _: (ChatId, EventId), _: &[ChatId]) -> Result<(), String> {
        Ok(())
    }

    fn set_life(&mut self, _: ChatId, _: Option<Life>) -> Result<(), String> {
        Ok(())
    }

    fn tidy(&mut self, _: &[Chat]) {}
}

impl Locking for Pretended {
    fn habits(&self) -> Habits {
        Habits {
            pause: Some(Pause::Hour),
            allows_capture: self.allows_capture,
            ..Habits::default()
        }
    }

    fn set_habits(&mut self, habits: Habits) {
        self.allows_capture = habits.allows_capture;
    }

    fn seconds(&self) -> u64 {
        0
    }
}

impl Opening for Pretended {
    fn open_once(&mut self, _: ChatId, _: &Message) -> Result<(), String> {
        Ok(())
    }

    fn opened(&self) -> Option<(ChatId, &Message)> {
        None
    }

    fn close_once(&mut self) {}
}

impl Changing for Pretended {
    fn change_passphrase(&mut self, _: &str, _: &str) {}

    fn change(&self) -> Option<Change> {
        self.change.clone()
    }

    fn forget_change(&mut self) {
        self.change = None;
    }
}

pub const fn standing(number: u8) -> Standing {
    match number {
        1 | 5 => Standing::Confirmed,
        2 => Standing::Blocked,
        4 | 7 => Standing::Requested,
        _ => Standing::Unconfirmed,
    }
}

/// One contact added a device.
pub fn news(number: u8) -> Vec<Line> {
    let line = Line {
        at: (NOW - AGES[1] - 5) * 60_000,
        change: ListChange::Devices {
            added: 1,
            removed: 0,
        },
    };
    Vec::from_iter((number == 5).then_some(line))
}

impl Unlocking for Pretended {
    fn system_unlock(&self) -> SystemUnlock {
        self.system
    }

    fn turn_on_system_unlock(&mut self, _: &str) -> Result<(), Refusal> {
        Ok(())
    }

    fn turn_off_system_unlock(&mut self) -> Result<(), String> {
        Ok(())
    }
}

/// The keychain in each state, for pictures. See ADR-0070.
#[cfg(any(test, feature = "tools"))]
pub mod keychain {
    use crate::pretended::{Pretended, chat_id};
    use crate::scenes::pretend;
    use alkanet_messaging_ui::{Backend, Panel, Refusal, Screen, Start, SystemUnlock, tr};

    fn me(screen: &mut Screen, system: SystemUnlock, panel: Panel) {
        let connect = Box::new(move |_: &Start<'_>| -> Result<Box<dyn Backend>, Refusal> {
            Ok(Box::new(Pretended {
                system,
                ..Pretended::default()
            }))
        });
        *screen = Screen::new(connect, true, 12);
        let _ = screen.enter();
        screen.open = Some(chat_id(1));
        screen.refresh();
        screen.panel = panel;
    }

    pub fn off(screen: &mut Screen) {
        me(screen, SystemUnlock::Off, Panel::Me);
    }

    pub fn on(screen: &mut Screen) {
        me(screen, SystemUnlock::On, Panel::Me);
    }

    pub fn missing(screen: &mut Screen) {
        me(screen, SystemUnlock::Unavailable, Panel::Me);
    }

    pub fn ask(screen: &mut Screen) {
        me(screen, SystemUnlock::Off, Panel::SystemUnlock);
    }

    /// The first screen after the keychain did not open the chats.
    pub fn failed(screen: &mut Screen) {
        pretend(screen, true);
        screen.problem = Some(tr!("keychain.failed").to_owned());
    }
}

/// Which of our pictures a pretended contact has.
pub const fn given(number: u8) -> Given {
    match number {
        1 | 5 => Given::Picture(2),
        2 => Given::Unknown,
        _ => Given::Nothing,
    }
}

/// With `copied`, a copy of that device of ours wrote to Ben, and a copy of one of Chidi's devices blocks his chat.
pub fn copies(copied: Option<&str>, number: u8) -> Copies {
    let block = [Block::Conflict, Block::Copy][usize::from(copied.is_some() && number == 2)];
    let own = Vec::from_iter(copied.filter(|_| number == 1).map(str::to_owned));
    Copies { block, own }
}

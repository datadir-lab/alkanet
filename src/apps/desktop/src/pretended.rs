// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Pretended people for pictures and tests.

use alkanet_crypto_core::Identity;
use alkanet_envelope_core::{Address, EventId, Media};
use alkanet_messaging_core::{
    Attachment, Compared, Doubt, Message, Names, Obstacle, State, Suggestion, Trouble, Way,
};
use alkanet_messaging_ui::{
    Account, Backend, Change, Chat, ChatId, Devices, Draft, FaceChoice, Look, Playing, Public,
    Unused, Visible, Wanted,
};
use alkanet_routes_core::Mode;

/// In minutes.
pub const NOW: u64 = 30_000_000;
pub const AGES: [u64; 7] = [3_000, 2_990, 185, 184, 183, 3, 0];

/// A message without text is a picture, and one with only this sign is a recording.
const VOICE: &str = "🎤";

const TALK: [(&str, State); 7] = [
    ("Are you coming to the garden on Sunday?", State::Received),
    ("Yes! I will bring the tomato plants 🍅", State::Delivered),
    (
        "Great. Please also bring the long hose, because the short one does not reach the beds at the \
         back, and nobody knows where the other one went.",
        State::Received,
    ),
    ("", State::Received),
    (VOICE, State::Delivered),
    ("What time?", State::Sent),
    ("I am at the gate", State::Waiting),
];

const ONCE: [(&str, State); 3] = [
    ("Are you coming to the garden on Sunday?", State::Received),
    (VOICE, State::Delivered),
    ("", State::Received),
];

const PLACES: [(&str, State); 3] = [
    ("Where do we meet?", State::Received),
    ("The old gate\ngeo:48.20820,16.37380", State::Delivered),
    ("geo:-33.85680,151.21530", State::Received),
];

const PUBLIC: &str = "alkanet-public:pretended";

/// The seventh is from the public address.
pub fn chat_id(number: u8) -> ChatId {
    let account = if number == 7 {
        Account::Public
    } else {
        Account::Private
    };
    let with = Identity([number; 33]);
    ChatId { account, with }
}

/// Someone whom a contact wants us to meet.
pub fn suggested(invite: &str) -> Suggestion {
    Suggestion {
        number: [0; 16],
        name: "Lena from the choir".to_owned(),
        invite: invite.to_owned(),
    }
}

fn attached(text: &str) -> Option<Attachment> {
    let media = match text {
        "" => Media::Picture,
        VOICE => Media::Voice,
        _ => return None,
    };
    Attachment::whole(media, b"pretended")
}

fn message((chat, index): (u8, u8), age: u64, (text, state): &(&str, State)) -> Message {
    Message {
        id: EventId([index; 16]),
        at: (NOW - age) * 60_000,
        text: (*text).to_owned(),
        attachment: attached(text),
        notes: crate::pretended_notes::notes(chat, index),
        state: *state,
    }
}

/// People who only exist in pictures.
#[derive(Default)]
pub struct Pretended {
    /// Before the first chat.
    pub is_alone: bool,
    pub chosen: Option<Look>,
    /// Whether we chose no picture of our own yet.
    pub has_no_face: bool,
    pub face_choice: Option<FaceChoice>,
    pub recording: Option<Draft>,
    pub playing: Option<Playing>,
    pub change: Option<Change>,
    /// Calls with Ana, and her call.
    pub calls: crate::pretended_calls::Calls,
    /// Whether screenshots may show the window.
    pub allows_capture: bool,
    pub system: alkanet_messaging_ui::SystemUnlock,
    /// How often a chat was marked as read.
    pub read: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    /// Our device whose copy wrote to Ben; Chidi's chat is then blocked by a copy, not a conflict (ADR-0072).
    pub copied: Option<&'static str>,
    pub visible: Option<Visible>,
}

impl Backend for Pretended {
    fn chats(&self) -> Vec<Chat> {
        let chat = |(number, name): (u8, &str), talk: &[(&str, State)]| Chat {
            with: chat_id(number),
            name: name.to_owned(),
            claimed: if matches!(number, 4 | 7) { "Bеn" } else { "" }.to_owned(),
            doubts: Vec::from_iter(
                matches!(number, 4 | 7).then(|| Doubt::Resembles("Ben".to_owned())),
            ),
            messages: (0..)
                .zip(AGES.iter().zip(talk))
                .map(|(index, (age, said))| message((number, index), *age, said))
                .collect(),
            unread: usize::from(number == 5),
            minute: NOW,
            unreadable: 0,
            receipts: true,
            calls: number == 1 && self.calls.allowed,
            call: self.calls.call.filter(|_| number == 1),
            labels: crate::pretended_notes::labels(number),
            wishes: crate::pretended_notes::wishes(number),
            introduced_by: (number == 5).then(|| chat_id(1)),
            suggestions: Vec::from_iter((number == 1).then(|| suggested(""))),
            told: (number != 2)
                .then(|| if matches!(number, 1 | 3) { "Ana" } else { "" }.to_owned()),
            given_picture: crate::pretended_notes::given(number),
            portrait: matches!(number, 1 | 5).then_some(1),
            asked: number == 6,
            checked: None,
            mode: [Mode::Private, Mode::Fast][usize::from(number == 2)],
            obstacle: (number == 3).then_some(Obstacle::TheirRelay),
            lines: crate::pretended_notes::news(number),
            devices: Devices::Known,
            copies: crate::pretended_notes::copies(self.copied, number),
            standing: crate::pretended_notes::standing(number),
        };
        if self.is_alone {
            return Vec::new();
        }
        vec![
            chat((1, "Ben"), &TALK),
            chat((2, "Chidi"), &TALK[1..2]),
            chat((3, "Garden group host"), &PLACES),
            chat((4, "Dana"), &[]),
            chat((5, "Omar"), &ONCE),
            chat((6, "City library"), &[]),
            chat((7, ""), &[]),
        ]
    }

    fn name(&self, _: Account) -> String {
        "Ana".to_owned()
    }

    fn relay(&self) -> String {
        "relay.example:4600".to_owned()
    }

    fn public(&self) -> Option<Public> {
        (!self.is_alone).then(|| Public {
            address: PUBLIC.to_owned(),
            visible: self.visible.unwrap_or(Visible::Now),
        })
    }

    fn open_public(&mut self, _: &str, _: &str) -> Result<(), String> {
        Ok(())
    }

    fn close_public(&mut self) {}

    fn wanted(&self) -> Vec<Wanted> {
        let wanted = |(name, trouble): (&str, Option<Trouble>)| Wanted {
            address: Address([0; 32]),
            name: name.to_owned(),
            trouble,
        };
        if self.is_alone {
            return Vec::new();
        }
        [
            ("City newspaper", None),
            ("Tenants union", Some(Trouble::False)),
        ]
        .map(wanted)
        .into()
    }

    fn ask(&mut self, _: Names<'_>, _: &str) -> Result<(), String> {
        Ok(())
    }

    fn stop_asking(&mut self, _: Address) {}

    fn invites(&self) -> Vec<Unused> {
        let unused = |(name, days): (&str, u64)| Unused {
            address: Address([0; 32]),
            name: name.to_owned(),
            days,
            spoiled: days == 1,
        };
        if self.is_alone {
            return Vec::new();
        }
        [("Omar", 13), ("Lara from the library", 1)]
            .map(unused)
            .into()
    }

    fn withdraw(&mut self, _: Address) -> Result<(), String> {
        Ok(())
    }

    fn allow(&mut self, _: ChatId, _: Option<&str>) -> Result<(), String> {
        Ok(())
    }

    fn invite(&mut self, _: &str) -> Result<String, String> {
        Ok("alkanet:pretended".to_owned())
    }

    fn accept(&mut self, _: Names<'_>, _: &str) -> Result<ChatId, String> {
        Err("Nobody is real here.".to_owned())
    }

    fn write(&mut self, _: ChatId, _: &str) -> Result<(), String> {
        Ok(())
    }

    fn mark_read(&mut self, _: ChatId) {
        self.read.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }

    fn code(&self, _: Account) -> Result<String, String> {
        Ok("0123456789".repeat(3))
    }

    fn compare(&mut self, _: ChatId, _: &str, _: Way) -> Result<Compared, String> {
        Ok(Compared::Different)
    }

    fn set_mode(&mut self, _: ChatId, _: Mode) -> Result<(), String> {
        Ok(())
    }

    fn rename(&mut self, _: &str) {}

    fn tell_name(&mut self, _: ChatId, _: &str) -> Result<(), String> {
        Ok(())
    }

    fn give_picture(&mut self, _: ChatId, _: bool) -> Result<(), String> {
        Ok(())
    }

    fn introduce(&mut self, _: [(ChatId, &str); 2]) -> Result<(), String> {
        Ok(())
    }

    fn meet(&mut self, _: ChatId, _: &Suggestion, _: Names<'_>) -> Result<Option<ChatId>, String> {
        Ok(None)
    }

    fn ignore(&mut self, _: ChatId, _: &Suggestion) {}

    fn set_receipts(&mut self, _: ChatId, _: bool) -> Result<(), String> {
        Ok(())
    }

    fn is_tor_missing(&self) -> bool {
        self.calls.call.is_none()
    }

    fn unblock(&mut self, _: ChatId) -> Result<(), String> {
        Ok(())
    }

    fn forget(&mut self, _: ChatId) -> Result<(), String> {
        Ok(())
    }

    fn problem(&self) -> Option<String> {
        None
    }
}

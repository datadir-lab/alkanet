// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A backend that fails a test as soon as anything asks it for something, except for the time.

use crate::backend::Backend;
use crate::chat_id::{Account, ChatId};
use crate::chats::Chat;
use crate::invites::Unused;
use crate::noting::Noting;
use crate::pictures::{Album, Look, Size};
use crate::public::Public;
use crate::searching::Wanted;
use alkanet_envelope_core::{Address, EventId, Life};
use alkanet_messaging_core::{Compared, Label, Message, Names, Suggestion, Way};
use alkanet_routes_core::Mode;
use std::path::Path;

/// The rest is in `panicking_parts_tests.rs`.
pub struct Panicking;

impl Backend for Panicking {
    fn chats(&self) -> Vec<Chat> {
        unreachable!("the practice used the backend")
    }

    fn name(&self, _: Account) -> String {
        unreachable!("the practice used the backend")
    }

    fn relay(&self) -> String {
        unreachable!("the practice used the backend")
    }

    fn public(&self) -> Option<Public> {
        unreachable!("the practice used the backend")
    }

    fn open_public(&mut self, _: &str, _: &str) -> Result<(), String> {
        unreachable!("the practice used the backend")
    }

    fn close_public(&mut self) {
        unreachable!("the practice used the backend")
    }

    fn wanted(&self) -> Vec<Wanted> {
        unreachable!("the practice used the backend")
    }

    fn ask(&mut self, _: Names<'_>, _: &str) -> Result<(), String> {
        unreachable!("the practice used the backend")
    }

    fn stop_asking(&mut self, _: Address) {
        unreachable!("the practice used the backend")
    }

    fn invites(&self) -> Vec<Unused> {
        unreachable!("the practice used the backend")
    }

    fn invite(&mut self, _: &str) -> Result<String, String> {
        unreachable!("the practice used the backend")
    }

    fn withdraw(&mut self, _: Address) -> Result<(), String> {
        unreachable!("the practice used the backend")
    }

    fn allow(&mut self, _: ChatId, _: Option<&str>) -> Result<(), String> {
        unreachable!("the practice used the backend")
    }

    fn accept(&mut self, _: Names<'_>, _: &str) -> Result<ChatId, String> {
        unreachable!("the practice used the backend")
    }

    fn write(&mut self, _: ChatId, _: &str) -> Result<(), String> {
        unreachable!("the practice used the backend")
    }

    fn mark_read(&mut self, _: ChatId) {
        unreachable!("the practice used the backend")
    }

    fn code(&self, _: Account) -> Result<String, String> {
        unreachable!("the practice used the backend")
    }

    fn compare(&mut self, _: ChatId, _: &str, _: Way) -> Result<Compared, String> {
        unreachable!("the practice used the backend")
    }

    fn set_mode(&mut self, _: ChatId, _: Mode) -> Result<(), String> {
        unreachable!("the practice used the backend")
    }

    fn rename(&mut self, _: &str) {
        unreachable!("the practice used the backend")
    }

    fn tell_name(&mut self, _: ChatId, _: &str) -> Result<(), String> {
        unreachable!("the practice used the backend")
    }

    fn introduce(&mut self, _: [(ChatId, &str); 2]) -> Result<(), String> {
        unreachable!("the practice used the backend")
    }

    fn meet(&mut self, _: ChatId, _: &Suggestion, _: Names<'_>) -> Result<Option<ChatId>, String> {
        unreachable!("the practice used the backend")
    }

    fn ignore(&mut self, _: ChatId, _: &Suggestion) {
        unreachable!("the practice used the backend")
    }

    fn set_receipts(&mut self, _: ChatId, _: bool) -> Result<(), String> {
        unreachable!("the practice used the backend")
    }

    fn is_tor_missing(&self) -> bool {
        unreachable!("the practice used the backend")
    }

    fn give_picture(&mut self, _: ChatId, _: bool) -> Result<(), String> {
        unreachable!("the practice used the backend")
    }

    fn unblock(&mut self, _: ChatId) -> Result<(), String> {
        unreachable!("the practice used the backend")
    }

    fn forget(&mut self, _: ChatId) -> Result<(), String> {
        unreachable!("the practice used the backend")
    }

    fn taking_down(&self) -> usize {
        unreachable!("the practice used the backend")
    }

    fn problem(&self) -> Option<String> {
        unreachable!("the practice used the backend")
    }
}

impl Album for Panicking {
    fn bytes(&self, _: ChatId, _: &Message) -> Option<Vec<u8>> {
        unreachable!("the practice used the backend")
    }

    fn look(&self, _: ChatId, _: &Message, _: Size) -> Look {
        unreachable!("the practice used the backend")
    }

    fn looks(&self) -> u64 {
        unreachable!("the practice used the backend")
    }

    fn choose(&mut self, _: &Path) {
        unreachable!("the practice used the backend")
    }

    fn chosen(&self) -> Option<Look> {
        unreachable!("the practice used the backend")
    }

    fn put_back(&mut self) {
        unreachable!("the practice used the backend")
    }

    fn send_chosen(&mut self, _: ChatId, _: bool) -> Result<(), String> {
        unreachable!("the practice used the backend")
    }
}

impl Noting for Panicking {
    fn reply(&mut self, _: ChatId, _: EventId, _: &str) -> Result<(), String> {
        unreachable!("the practice used the backend")
    }

    fn react(&mut self, _: ChatId, _: EventId, _: &str) -> Result<(), String> {
        unreachable!("the practice used the backend")
    }

    fn change(&mut self, _: ChatId, _: EventId, _: &str) -> Result<(), String> {
        unreachable!("the practice used the backend")
    }

    fn take_back(&mut self, _: ChatId, _: EventId) -> Result<(), String> {
        unreachable!("the practice used the backend")
    }

    fn delete_message(&mut self, _: ChatId, _: EventId) -> Result<(), String> {
        unreachable!("the practice used the backend")
    }

    fn star(&mut self, _: ChatId, _: EventId, _: bool) -> Result<(), String> {
        unreachable!("the practice used the backend")
    }

    fn forward(&mut self, _: (ChatId, EventId), _: &[ChatId]) -> Result<(), String> {
        unreachable!("the practice used the backend")
    }

    fn set_life(&mut self, _: ChatId, _: Option<Life>) -> Result<(), String> {
        unreachable!("the practice used the backend")
    }

    fn tidy(&mut self, _: &[Chat]) {
        unreachable!("the practice used the backend")
    }

    fn label(&mut self, _: ChatId, _: Label, _: bool) -> Result<(), String> {
        unreachable!("the practice used the backend")
    }
}

impl crate::calling::Calling for Panicking {
    fn allow_calls(&mut self, _: ChatId, _: bool) -> Result<(), String> {
        unreachable!("the practice used the backend")
    }

    fn start_call(&mut self, _: ChatId) -> Result<(), String> {
        unreachable!("the practice used the backend")
    }

    fn accept_call(&mut self, _: ChatId) -> Result<(), String> {
        unreachable!("the practice used the backend")
    }

    fn hang_up(&mut self, _: ChatId) {
        unreachable!("the practice used the backend")
    }

    fn call_ended(&mut self) -> Option<String> {
        None
    }
}

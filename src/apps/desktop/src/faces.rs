// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Pictures of people: ours, and those that contacts gave us. Both are decoded in the program that decodes
//! pictures, never here. See ADR-0062.

use crate::errors::explain;
use crate::pictures::{Job, KEPT, Key, LARGEST_FILE, Task, for_screen, open};
use crate::running::Running;
use alkanet_messaging_ui::{Account, ChatId, Look, Size};
use alkanet_pictures_core::{PORTRAIT_BYTES, PORTRAIT_SIDE, Trouble};
use alkanet_pictures_helper::Helper;
use std::path::Path;

const THEIRS: u8 = 0xf1;
const OURS: u8 = 0xf2;
const CHOSEN: u8 = 0xf3;

/// The IDs of messages are random, so these keys do not meet them.
fn key(chat: ChatId, kind: u8, number: u64) -> Key {
    let mut id = [kind; 16];
    id[8..].copy_from_slice(&number.to_be_bytes());
    (chat, id, Size::Face)
}

impl Running {
    /// What can be seen now. The first time, it starts to decode.
    fn kept_or_started(&self, key: Key, job: Job) -> Look {
        let mut kept = open(&self.pictures.shelf);
        if let Some((_, look)) = kept.looks.iter().find(|(other, _)| *other == key) {
            return look.clone();
        }
        if self.pictures.tasks.send(Task::Run(key, job)).is_err() {
            return Look::Never(Trouble::Missing);
        }
        kept.looks.push_back((key, Look::Soon));
        if kept.looks.len() > KEPT {
            kept.looks.pop_front();
        }
        Look::Soon
    }

    pub(crate) fn face_of(&self, chat: ChatId, given_at: u64) -> Option<Look> {
        let reader = self.of(chat.account).ok()?.reader();
        let with = chat.with;
        let job: Job = Box::new(move |helper| show(helper, reader.read_picture_of(with)));
        Some(self.kept_or_started(key(chat, THEIRS, given_at), job))
    }

    pub(crate) fn own_face_in(&self, account: Account) -> Option<Look> {
        let device = self.of(account).ok()?;
        let (me, version, has) = device.act(|client, _| {
            (
                client.me(),
                client.picture_version(),
                client.picture().is_some(),
            )
        });
        if !has {
            return None;
        }
        let reader = device.reader();
        let job: Job =
            Box::new(move |helper| show(helper, reader.own_picture().map(|(picture, _)| picture)));
        let me = ChatId { account, with: me };
        Some(self.kept_or_started(key(me, OURS, version), job))
    }

    pub(crate) fn version_in(&self, account: Account) -> u64 {
        let device = self.of(account);
        device.map_or(0, |device| device.act(|client, _| client.picture_version()))
    }

    /// Cleans the file in the background, and then makes it our picture. Nobody is told.
    pub(crate) fn choose_face_in(&self, account: Account, file: &Path) {
        let Ok(device) = self.of(account) else {
            return;
        };
        let (reader, file) = (device.reader(), file.to_owned());
        let me = device.act(|client, _| client.me());
        let job: Job = Box::new(move |helper| match clean(helper, &file) {
            Ok(picture) => match reader.set_picture(picture) {
                Ok(()) => Look::Soon,
                Err(_) => Look::Never(Trouble::Broken),
            },
            Err(trouble) => Look::Never(trouble),
        });
        let chosen = key(ChatId { account, with: me }, CHOSEN, 0);
        let _ = self.pictures.tasks.send(Task::Run(chosen, job));
    }

    pub(crate) fn give_face(&self, with: ChatId, is_given: bool) -> Result<(), String> {
        let device = self.of(with.account)?;
        let done = device.act(|client, moment| {
            if is_given {
                client.give_picture(with.with, moment)
            } else {
                client.take_picture_back(with.with, moment)
            }
        });
        done.map_err(explain)
    }
}

/// Only the kind of picture that our app makes is decoded, at most 512 pixels on each side.
fn show(helper: Option<&Helper>, picture: Option<Vec<u8>>) -> Look {
    let shown = picture
        .ok_or(Trouble::Missing)
        .and_then(|picture| helper.ok_or(Trouble::Missing)?.show(picture, PORTRAIT_SIDE));
    shown.map_or_else(Look::Never, |pixels| Look::Ready(for_screen(&pixels)))
}

fn clean(helper: Option<&Helper>, file: &Path) -> Result<Vec<u8>, Trouble> {
    let content = alkanet_messaging_disk::read_chosen(file, LARGEST_FILE);
    let content = content
        .map_err(|_| Trouble::Broken)?
        .ok_or(Trouble::TooLarge)?;
    helper
        .ok_or(Trouble::Missing)?
        .portrait(content, PORTRAIT_BYTES)
}

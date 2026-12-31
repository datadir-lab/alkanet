// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What can be opened once. See ADR-0046.

use crate::errors::explain;
use crate::running::Running;
use alkanet_envelope_core::{EventId, Media};
use alkanet_messaging_core::{Attachment, CommandError, Message};
use alkanet_messaging_driver::Unopened;
use alkanet_messaging_ui::{ChatId, Opening, tr};
use std::sync::Arc;

/// Reads the bytes of a picture or a recording, in the thread that needs them (ADR-0054).
pub type Source = Box<dyn FnOnce() -> Option<Vec<u8>> + Send>;

impl Running {
    /// Where the bytes of a picture or a recording come from. Nothing is read yet.
    pub(crate) fn source(&self, chat: ChatId, message: &Message) -> Option<Source> {
        if let Some((_, _, bytes)) = self
            .opened
            .as_ref()
            .filter(|(of, opened, _)| (*of, opened.id) == (chat, message.id))
        {
            let bytes = Arc::clone(bytes);
            return Some(Box::new(move || Some(bytes.to_vec())));
        }
        let reader = self.of(chat.account).ok()?.reader();
        let (with, of) = (chat.with, message.id);
        Some(Box::new(move || reader.read(with, of)))
    }

    /// Sends a picture or a recording.
    pub(crate) fn send_attachment(
        &self,
        to: ChatId,
        (media, bytes): (Media, &[u8]),
        is_once: bool,
    ) -> Result<(), String> {
        let sent = self.of(to.account)?.act(|client, moment| {
            if is_once {
                client.attach_once(to.with, media, bytes, moment)
            } else {
                client.attach(to.with, media, bytes, moment)
            }
        });
        sent.map(drop).map_err(|error| match (error, media) {
            (CommandError::TooLong, Media::Picture) => tr!("picture.too-large").to_owned(),
            (other, _) => explain(other),
        })
    }
}

impl Opening for Running {
    fn open_once(&mut self, chat: ChatId, message: &Message) -> Result<(), String> {
        let media = message.attachment.as_ref().map(Attachment::media);
        // Otherwise it would be erased, and nobody would have seen it.
        if media == Some(Media::Picture) && !self.pictures.can_show() {
            return Err(tr!("picture.no-helper").to_owned());
        }
        let device = self.of(chat.account)?;
        let (opened, bytes) = device
            .open_once(chat.with, message.id)
            .map_err(|unopened| match unopened {
                Unopened::Refused(error) => explain(error),
                Unopened::Unreadable => tr!("once.unreadable").to_owned(),
            })?;
        self.opened = Some((chat, opened, bytes.into()));
        Ok(())
    }

    fn opened(&self) -> Option<(ChatId, &Message)> {
        let (chat, message, _) = self.opened.as_ref()?;
        Some((*chat, message))
    }

    fn close_once(&mut self) {
        if let Some((chat, message, _)) = self.opened.take() {
            let is_other = |of: ChatId, id: EventId| (of, id) != (chat, message.id);
            self.pictures.keep(is_other);
            self.voices.keep(is_other);
        }
    }
}

// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Both sides of a chat learn the newest device list of the other, even when a relay drops the messages that
//! carry it. Every event names the lists that its author knows, and whoever is behind is shown the new one. See
//! the spec about several devices, section 3.

use crate::client::{Client, CommandError};
use crate::contact::Contact;
use crate::records::Part;
use crate::who::{NOBODY, Who};
use alkanet_crypto_core::{Identity, Moment, Sessions};
use alkanet_envelope_core::{FormatError, Known, Lists, Reader, Writer};
use alkanet_identity_core::News;

/// How often a contact who names an older list of ours is shown the new one, in milliseconds. A hostile contact
/// cannot make us send our proof, about 16 KB, again and again.
pub const SHOW_AGAIN_AFTER: u64 = 24 * 3_600_000;

/// What happened to a contact's account, as one line in the chat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// The recovery phrase was used to name another main device.
    MainReplaced,
    /// The recovery phrase was replaced.
    PhraseReplaced,
    /// Devices were added or removed.
    Devices { added: u8, removed: u8 },
    /// Two different versions of the account exist. The chat is blocked.
    Conflict,
    /// The person asked the contact in another way, and unblocked the chat.
    Unblocked,
    /// One of the contact's devices seems to run twice. The chat is blocked (ADR-0072).
    Copied,
}

impl Change {
    /// The one line for this news, or `None` if nothing changed that people see, such as a weekly list.
    #[must_use]
    pub fn from_news(news: &News) -> Option<Self> {
        let count = |devices: &[Identity]| u8::try_from(devices.len()).unwrap_or(u8::MAX);
        let (added, removed) = (count(&news.added), count(&news.removed));
        if news.main_replaced {
            Some(Self::MainReplaced)
        } else if news.phrase_replaced {
            Some(Self::PhraseReplaced)
        } else if added > 0 || removed > 0 {
            Some(Self::Devices { added, removed })
        } else {
            None
        }
    }

    fn write(self, writer: Writer) -> Writer {
        let (kind, added, removed) = match self {
            Self::MainReplaced => (1, 0, 0),
            Self::PhraseReplaced => (2, 0, 0),
            Self::Devices { added, removed } => (3, added, removed),
            Self::Conflict => (4, 0, 0),
            Self::Unblocked => (5, 0, 0),
            Self::Copied => (6, 0, 0),
        };
        writer.byte(kind).byte(added).byte(removed)
    }

    fn read(value: &mut Reader<'_>) -> Result<Self, FormatError> {
        let (kind, added, removed) = (value.byte()?, value.byte()?, value.byte()?);
        Ok(match (kind, added, removed) {
            (1, 0, 0) => Self::MainReplaced,
            (2, 0, 0) => Self::PhraseReplaced,
            (3, _, _) => Self::Devices { added, removed },
            (4, 0, 0) => Self::Conflict,
            (5, 0, 0) => Self::Unblocked,
            (6, 0, 0) => Self::Copied,
            _ => return Err(FormatError::Invalid),
        })
    }
}

/// News about a contact's account, shown between the messages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line {
    /// When we learned it, by our clock.
    pub at: u64,
    pub change: Change,
}

/// What a contact said about the device lists.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Following {
    /// The newest list of their own that they named. Only their signed proof changes what we know.
    pub(crate) theirs: Known,
    /// When we last showed them our list because they named an older one.
    pub(crate) shown_at: Option<u64>,
    /// The newest list of ours that they named, to count who has it. What they claim, not proof.
    pub(crate) yours: Known,
}

/// Lines kept per chat. The oldest go first.
const MAX_LINES: usize = 100;

impl Contact {
    /// The list of their account that we know, if they showed it.
    #[must_use]
    pub fn known_list(&self) -> Option<Known> {
        match &self.who {
            Who::Known(account) => Some(account.known()),
            _ => None,
        }
    }

    /// Whether they named a newer list of theirs than we have, and we wait for it.
    #[must_use]
    pub fn awaits_list(&self) -> bool {
        self.known_list()
            .is_some_and(|known| self.following.theirs > known)
    }

    /// Whether their list is so old that only their main device is written to, because someone may hide a newer one.
    #[must_use]
    pub fn list_is_old(&self, now: u64) -> bool {
        matches!(&self.who, Who::Known(account) if account.is_stale(now))
    }

    pub(crate) fn add_line(&mut self, at: u64, change: Change) {
        if self.lines.len() >= MAX_LINES {
            self.lines.remove(0);
        }
        self.lines.push(Line { at, change });
    }

    pub(crate) fn write_lists(&self, writer: Writer) -> Writer {
        let shown_at = self.following.shown_at.unwrap_or(u64::MAX);
        let writer = writer
            .number(self.following.theirs.term)
            .number(self.following.theirs.number)
            .number(shown_at)
            .number(self.lines.len() as u64);
        let lines = self.lines.iter();
        lines.fold(writer, |writer, line| {
            line.change.write(writer.number(line.at))
        })
    }

    /// Which list of ours they named. It comes last in the record of a contact.
    pub(crate) fn write_yours(&self, writer: Writer) -> Writer {
        let yours = self.following.yours;
        writer.number(yours.term).number(yours.number)
    }

    /// Reads what [`Contact::write_yours`] wrote. Contacts saved before do not say it.
    pub(crate) fn read_yours(&mut self, value: &mut Reader<'_>) -> Result<(), FormatError> {
        if !value.is_empty() {
            self.following.yours = Known {
                term: value.number()?,
                number: value.number()?,
            };
        }
        Ok(())
    }

    /// Reads what [`Contact::write_lists`] wrote. Contacts saved before have nothing.
    pub(crate) fn read_lists(&mut self, value: &mut Reader<'_>) -> Result<(), FormatError> {
        if value.is_empty() {
            return Ok(());
        }
        self.following.theirs = Known {
            term: value.number()?,
            number: value.number()?,
        };
        let shown_at = value.number()?;
        self.following.shown_at = (shown_at != u64::MAX).then_some(shown_at);
        let count = usize::try_from(value.number()?).map_err(|_| FormatError::TooLarge)?;
        if count > MAX_LINES {
            return Err(FormatError::TooLarge);
        }
        for _ in 0..count {
            let at = value.number()?;
            self.lines.push(Line {
                at,
                change: Change::read(value)?,
            });
        }
        Ok(())
    }
}

impl<S: Sessions> Client<S> {
    /// What to name in an event to this contact, or `None` until they showed their account.
    pub(crate) fn lists_for(&self, to: Identity) -> Option<Lists> {
        let yours = self.contacts.get(&to)?.known_list()?;
        Some(Lists {
            yours,
            mine: self.own.known(),
        })
    }

    /// A contact named the lists that they know. If they have an older one of ours, they are shown ours again.
    pub(crate) fn heard_lists(&mut self, from: Identity, lists: Lists, moment: &mut Moment<'_>) {
        let ours = self.own.known();
        let Some(contact) = self.contacts.get_mut(&from) else {
            return;
        };
        if contact.known_list().is_none() {
            return;
        }
        if lists.mine > contact.following.theirs {
            contact.following.theirs = lists.mine;
            self.unsaved.mark(Part::Contact(from));
        }
        if lists.yours > contact.following.yours {
            contact.following.yours = lists.yours;
            self.unsaved.mark(Part::Contact(from));
        }
        let due = contact
            .following
            .shown_at
            .is_none_or(|at| moment.now >= at.saturating_add(SHOW_AGAIN_AFTER));
        if lists.yours < ours && due {
            contact.following.shown_at = Some(moment.now);
            self.unsaved.mark(Part::Contact(from));
            // If it cannot be sent now, their next event asks again.
            let _ = self.show_account(from, &NOBODY, &[], moment);
        }
    }

    /// Signs our list again if it is a week old, and shows it to every contact who knows our account. Done at
    /// every start, see [`Client::restore`].
    pub fn renew(&mut self, moment: &mut Moment<'_>) {
        let before = self.own_listed();
        if self.own.renew(moment.again()) {
            self.show_new_list(&before, moment);
        }
    }

    /// The person asked the contact in another way, for example by phone, and trusts the list that we knew before
    /// the conflict, or that none of their devices runs twice. Another conflict or copy blocks the chat again.
    ///
    /// # Errors
    /// If there is no such contact, or it is not blocked by a conflict or a copy.
    pub fn unblock(&mut self, with: Identity, now: u64) -> Result<(), CommandError> {
        let contact = self
            .contacts
            .get_mut(&with)
            .ok_or(CommandError::UnknownContact)?;
        let conflict = matches!(&contact.who, Who::Known(account) if account.is_blocked());
        if !conflict && !contact.chains.blocked {
            return Err(CommandError::NotPossible);
        }
        if let Who::Known(account) = &mut contact.who
            && conflict
        {
            account.unblock();
        }
        contact.chains.blocked = false;
        contact.add_line(now, Change::Unblocked);
        self.unsaved.mark(Part::Contact(with));
        self.unsaved.mark(Part::Chains(Some(with)));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::Change;
    use alkanet_crypto_core::Identity;
    use alkanet_identity_core::News;
    use alloc::vec;

    #[test]
    fn the_most_important_news_is_the_line() {
        let device = Identity([1; 33]);
        let devices = News {
            added: vec![device],
            removed: vec![device, device],
            ..News::default()
        };
        assert_eq!(
            Change::from_news(&devices),
            Some(Change::Devices {
                added: 1,
                removed: 2
            })
        );
        let main = News {
            main_replaced: true,
            phrase_replaced: true,
            ..devices.clone()
        };
        assert_eq!(Change::from_news(&main), Some(Change::MainReplaced));
        let phrase = News {
            phrase_replaced: true,
            ..devices
        };
        assert_eq!(Change::from_news(&phrase), Some(Change::PhraseReplaced));
        assert_eq!(Change::from_news(&News::default()), None);
    }
}

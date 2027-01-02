// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What own devices tell each other about the state of a chat: what was read, its settings, and that it was
//! deleted. See `docs/specs/2026-12-26-several-devices.md`, section 5.

use crate::bytes::{FormatError, Reader, Writer};
use crate::devices::{Between, FORGOTTEN, READ, SETTINGS};
use crate::event::{EventId, MAX_NAME};
use alloc::string::String;
use alloc::vec::Vec;

/// The most message IDs in one read event. More become several events.
pub const MAX_READ: usize = 256;
/// The most devices in the version of a setting.
pub const MAX_VERSION: usize = 5;

/// One setting of a chat, as the author's devices share it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Setting {
    /// Whether the chat is in private mode, else fast.
    Private(bool),
    /// What the author calls the contact.
    Name(String),
    /// The labels of the chat, as saved.
    Labels(u8),
    /// Whether the contact is told that messages arrived.
    Receipts(bool),
}

pub fn write(between: &Between) -> Result<(u8, Vec<u8>), FormatError> {
    Ok(match between {
        Between::Read { chat, ids } => {
            if ids.len() > MAX_READ {
                return Err(FormatError::TooLarge);
            }
            let writer = Writer::new().fixed(chat).number(ids.len() as u64);
            let writer = ids.iter().fold(writer, |writer, id| writer.fixed(&id.0));
            (READ, writer.finish())
        }
        Between::Settings {
            chat,
            setting,
            version,
        } => {
            if version.len() > MAX_VERSION {
                return Err(FormatError::TooLarge);
            }
            // One form only: sorted by device, each device once.
            if version.windows(2).any(|pair| pair[0].0 >= pair[1].0) {
                return Err(FormatError::Invalid);
            }
            let writer = write_setting(Writer::new().fixed(chat), setting)?;
            let writer =
                writer.byte(u8::try_from(version.len()).map_err(|_| FormatError::TooLarge)?);
            let writer = version.iter().fold(writer, |writer, (device, count)| {
                writer.fixed(device).number(*count)
            });
            (SETTINGS, writer.finish())
        }
        Between::Forgotten { chat, at } => {
            (FORGOTTEN, Writer::new().fixed(chat).number(*at).finish())
        }
        _ => return Err(FormatError::Invalid),
    })
}

fn write_setting(writer: Writer, setting: &Setting) -> Result<Writer, FormatError> {
    Ok(match setting {
        Setting::Private(on) => writer.byte(1).byte((*on).into()),
        Setting::Name(name) => {
            if name.len() > MAX_NAME {
                return Err(FormatError::TooLarge);
            }
            writer.byte(2).sized(name.as_bytes())
        }
        Setting::Labels(labels) => writer.byte(3).byte(*labels),
        Setting::Receipts(on) => writer.byte(4).byte((*on).into()),
    })
}

/// Reads the content of one of these kinds. The caller checks that nothing is left.
pub fn read(kind: u8, reader: &mut Reader<'_>) -> Result<Between, FormatError> {
    let chat = reader.fixed()?;
    Ok(match kind {
        READ => {
            let count = reader.number()?;
            if count > MAX_READ as u64 {
                return Err(FormatError::TooLarge);
            }
            let ids = (0..count).map(|_| reader.fixed().map(EventId));
            Between::Read {
                chat,
                ids: ids.collect::<Result<_, _>>()?,
            }
        }
        SETTINGS => {
            let setting = read_setting(reader)?;
            let count = usize::from(reader.byte()?);
            if count > MAX_VERSION {
                return Err(FormatError::TooLarge);
            }
            let version = (0..count).map(|_| Ok((reader.fixed()?, reader.number()?)));
            Between::Settings {
                chat,
                setting,
                version: version.collect::<Result<_, FormatError>>()?,
            }
        }
        FORGOTTEN => Between::Forgotten {
            chat,
            at: reader.number()?,
        },
        _ => return Err(FormatError::Invalid),
    })
}

fn read_setting(reader: &mut Reader<'_>) -> Result<Setting, FormatError> {
    let on = |reader: &mut Reader<'_>| match reader.byte()? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(FormatError::Invalid),
    };
    Ok(match reader.byte()? {
        1 => Setting::Private(on(reader)?),
        2 => {
            let name = reader.text()?;
            if name.len() > MAX_NAME {
                return Err(FormatError::TooLarge);
            }
            Setting::Name(name)
        }
        3 => Setting::Labels(reader.byte()?),
        4 => Setting::Receipts(on(reader)?),
        _ => return Err(FormatError::Invalid),
    })
}

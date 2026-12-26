// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! One sealed record: its drawer in the open, and everything else encrypted.

use alkanet_crypto_core::{CryptoError, Drawer, Identity, Random, Vault};
use alkanet_envelope_core::{FormatError, Reader, Writer};
use alkanet_messaging_core::Place;

const DRAWER: usize = 16;
/// Lengths are rounded up to this, so that they say less about short messages.
const STEP: usize = 256;

pub fn drawer(row: &[u8]) -> Option<Drawer> {
    row.first_chunk::<DRAWER>().map(|name| Drawer(*name))
}

pub fn seal(
    vault: &impl Vault,
    drawer: Drawer,
    number: u64,
    (place, value): (&Place, &[u8]),
    random: &mut dyn Random,
) -> Result<Vec<u8>, CryptoError> {
    let chat = place.chat.as_ref().map_or(&[][..], |chat| &chat.0);
    let content = Writer::new().sized(chat).sized(&place.key).sized(value);
    let mut content = content.finish();
    content.resize(content.len().next_multiple_of(STEP), 0);
    let sealed = vault.seal(drawer, &number.to_be_bytes(), &content, random)?;
    Ok([drawer.0.as_slice(), &sealed].concat())
}

pub fn open(vault: &impl Vault, number: u64, row: &[u8]) -> Option<(Place, Vec<u8>)> {
    let sealed = row.get(DRAWER..)?;
    let content = vault.open(drawer(row)?, &number.to_be_bytes(), sealed);
    read(&content.ok()?).ok()
}

fn read(content: &[u8]) -> Result<(Place, Vec<u8>), FormatError> {
    let mut reader = Reader::new(content);
    let chat = match reader.sized()? {
        [] => None,
        chat => Some(Identity(chat.try_into().map_err(|_| FormatError::Invalid)?)),
    };
    let key = reader.sized()?.to_vec();
    Ok((Place { chat, key }, reader.sized()?.to_vec()))
}

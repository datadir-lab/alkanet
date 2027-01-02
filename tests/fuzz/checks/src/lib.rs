// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What must hold for any bytes given to a decoder of the message format (ADR-0064).
//!
//! Each function panics if something does not hold. The fuzz targets in `tests/fuzz` and the stable
//! test in `tests/decoders.rs` call the same functions.

use alkanet_envelope_core::{Body, Envelope, Event};
use alkanet_groups_core::{decode_list, encode_list};

/// The sizes that a padded event may have, as `docs/protocol/message-format.md` says.
pub const SIZE_CLASSES: [usize; 6] = [256, 1_024, 4_096, 16_384, 32_768, 65_536];

/// Decoding never panics, and an envelope that decodes has exactly these bytes as its one form.
///
/// # Panics
/// If the decoded envelope does not encode to the same bytes.
pub fn envelope(bytes: &[u8]) {
    let Ok(decoded) = Envelope::decode(bytes) else {
        return;
    };
    let again = decoded.encode();
    assert!(
        again.as_deref() == Ok(bytes),
        "an envelope has a second form: {decoded:?} encodes to {again:?}"
    );
}

/// Decoding never panics, and an event that decodes has exactly these bytes as its one form, in one of
/// the size classes.
///
/// An event from a newer version decodes to [`Body::Unknown`]. This version cannot write those by design,
/// so only for them may encoding fail.
///
/// # Panics
/// If the decoded event does not encode to the same bytes, or not to a size class.
pub fn event(bytes: &[u8]) {
    let Ok(decoded) = Event::decode(bytes) else {
        return;
    };
    let again = match decoded.encode() {
        Ok(again) => again,
        Err(_) if matches!(decoded.body, Body::Unknown { .. }) => return,
        Err(error) => panic!("a decoded event cannot be encoded again: {error:?}, {decoded:?}"),
    };
    assert!(
        SIZE_CLASSES.contains(&again.len()),
        "an event encodes to {} bytes, which is no size class",
        again.len()
    );
    assert!(again == bytes, "an event has a second form: {decoded:?}");
}

/// Decoding a member list of a group never panics, and a list that decodes has exactly these bytes as its
/// one form (`docs/protocol/message-format.md`, "Group members").
///
/// # Panics
/// If the decoded list does not encode to the same bytes.
pub fn members(bytes: &[u8]) {
    let Ok(decoded) = decode_list(bytes) else {
        return;
    };
    let again = encode_list(&decoded);
    assert!(
        again.as_deref() == Ok(bytes),
        "a member list has a second form: {decoded:?} encodes to {again:?}"
    );
}

// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Hides the length of an event by filling it up to one of a few sizes.

use crate::bytes::{FormatError, Reader, Writer};
use alloc::vec::Vec;

/// Sizes after padding. An observer learns only which one was used.
const CLASSES: [usize; 6] = [256, 1_024, 4_096, 16_384, 32_768, 65_536];
const LENGTH: usize = 4;

/// Pads to the smallest class that fits, but at least to `smallest`.
pub fn pad(event: &[u8], smallest: usize) -> Result<Vec<u8>, FormatError> {
    let needed = (event.len() + LENGTH).max(smallest);
    let class = CLASSES.into_iter().find(|class| *class >= needed);
    let class = class.ok_or(FormatError::TooLarge)?;
    let mut padded = Writer::new().sized(event).finish();
    padded.resize(class, 0);
    Ok(padded)
}

pub fn unpad(padded: &[u8]) -> Result<&[u8], FormatError> {
    if !CLASSES.contains(&padded.len()) {
        return Err(FormatError::WrongLength);
    }
    let mut reader = Reader::new(padded);
    let event = reader.sized()?;
    let rest = reader.take(padded.len() - LENGTH - event.len())?;
    if rest.iter().any(|byte| *byte != 0) {
        return Err(FormatError::Invalid);
    }
    Ok(event)
}

#[cfg(test)]
mod tests {
    use super::{CLASSES, pad, unpad};
    use crate::FormatError;
    use alloc::vec;

    const LARGEST: usize = 65_532;

    #[test]
    fn lengths_become_classes() {
        for (length, class) in [(0, 256), (252, 256), (253, 1_024), (LARGEST, 65_536)] {
            let event = vec![7; length];
            let padded = pad(&event, 0).unwrap();
            assert_eq!(padded.len(), class, "{length}");
            assert_eq!(unpad(&padded).unwrap(), event);
        }
        assert_eq!(pad(&vec![7; LARGEST + 1], 0), Err(FormatError::TooLarge));
    }

    #[test]
    fn rejects_padding_that_could_hide_something() {
        let mut padded = pad(b"event", 0).unwrap();
        padded[CLASSES[0] - 1] = 1;
        assert_eq!(unpad(&padded), Err(FormatError::Invalid));
        assert_eq!(unpad(&[0; 255]), Err(FormatError::WrongLength));
        assert_eq!(unpad(&[0xFF; 256]), Err(FormatError::WrongLength));
    }
}

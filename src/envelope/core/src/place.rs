// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A place in a message. It is a text that ends with a `geo:` address, as in RFC 5870. See ADR-0048.

use alloc::borrow::ToOwned;
use alloc::format;
use alloc::string::{String, ToString};
use core::fmt;

/// A degree has this many parts. One is about a metre.
const PARTS: u32 = 100_000;
const SCHEME: &str = "geo:";

/// How far north and east, in [`PARTS`] of a degree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position {
    north: i32,
    east: i32,
}

impl Position {
    /// Reads what people copy from a map, such as `48.20820, 16.37380` or `48.2° N, 16.4° E`.
    #[must_use]
    pub fn read(text: &str) -> Option<Self> {
        let text = text.trim();
        let text = text.strip_prefix(SCHEME).unwrap_or(text);
        let (north, east) = text.split_once(',')?;
        Some(Self {
            north: degrees(north, 90, ['N', 'S'])?,
            east: degrees(east, 180, ['E', 'W'])?,
        })
    }
}

impl fmt::Display for Position {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [north, east] = [self.north, self.east].map(|value| {
            let sign = if value < 0 { "-" } else { "" };
            let value = value.unsigned_abs();
            format!("{sign}{}.{:05}", value / PARTS, value % PARTS)
        });
        write!(to, "{north}, {east}")
    }
}

fn degrees(text: &str, most: u32, [plus, minus]: [char; 2]) -> Option<i32> {
    let text = text.trim();
    let (text, is_minus) = match text.strip_suffix(minus) {
        Some(text) => (text, true),
        None => (text.strip_suffix(plus).unwrap_or(text), false),
    };
    let text = text.trim_end();
    let text = text.strip_suffix('°').unwrap_or(text);
    let (text, is_minus) = match text.strip_prefix('-') {
        // Nobody knows what is meant by both.
        Some(_) if is_minus => return None,
        Some(text) => (text, true),
        None => (text, is_minus),
    };
    let (whole, rest) = text.split_once('.').unwrap_or((text, "0"));
    let is_number =
        |digits: &str| !digits.is_empty() && digits.chars().all(|digit| digit.is_ascii_digit());
    if !is_number(whole) || !is_number(rest) {
        return None;
    }
    // One digit more than we keep, for rounding.
    let rest: String = rest.chars().chain("000000".chars()).take(6).collect();
    let rest: u32 = rest.parse().ok()?;
    let whole: u32 = whole.parse().ok().filter(|whole| *whole <= most)?;
    let value = whole * PARTS + (rest + 5) / 10;
    let value = i32::try_from(value)
        .ok()
        .filter(|_| value <= most * PARTS)?;
    Some(if is_minus { -value } else { value })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    /// Empty if there is none.
    pub name: String,
    pub position: Position,
}

impl Place {
    /// The place in a message, or `None` if it is another text. Whatever a card would not show makes it a text.
    #[must_use]
    pub fn read(text: &str) -> Option<Self> {
        let (name, address) = text.rsplit_once('\n').unwrap_or(("", text));
        let place = Self {
            name: name.to_owned(),
            position: Position::read(address)?,
        };
        (!name.contains('\n') && place.text() == text).then_some(place)
    }

    /// The message. Apps that know no places show it as it is.
    #[must_use]
    pub fn text(&self) -> String {
        let address = self.position.to_string().replace(' ', "");
        if self.name.is_empty() {
            format!("{SCHEME}{address}")
        } else {
            format!("{}\n{SCHEME}{address}", self.name)
        }
    }
}

// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Pixels without anything else: three bytes each, row by row.

use alloc::vec::Vec;

/// Decoded pixels. The size always matches the content.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pixels {
    width: u32,
    height: u32,
    rgb: Vec<u8>,
}

/// How a camera was held, as the number that cameras write into a photo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Turn {
    #[default]
    None,
    Mirrored,
    Half,
    HalfMirrored,
    LeftMirrored,
    Right,
    RightMirrored,
    Left,
}

impl Turn {
    #[must_use]
    pub const fn from_number(number: u16) -> Self {
        match number {
            2 => Self::Mirrored,
            3 => Self::Half,
            4 => Self::HalfMirrored,
            5 => Self::LeftMirrored,
            6 => Self::Right,
            7 => Self::RightMirrored,
            8 => Self::Left,
            _ => Self::None,
        }
    }

    const fn swaps_sides(self) -> bool {
        matches!(
            self,
            Self::LeftMirrored | Self::Right | Self::RightMirrored | Self::Left
        )
    }

    /// Where a pixel of the turned picture comes from.
    const fn origin(
        self,
        (x, y): (usize, usize),
        (width, height): (usize, usize),
    ) -> (usize, usize) {
        match self {
            Self::None => (x, y),
            Self::Mirrored => (width - 1 - x, y),
            Self::Half => (width - 1 - x, height - 1 - y),
            Self::HalfMirrored => (x, height - 1 - y),
            Self::LeftMirrored => (y, x),
            Self::Right => (y, height - 1 - x),
            Self::RightMirrored => (width - 1 - y, height - 1 - x),
            Self::Left => (width - 1 - y, x),
        }
    }
}

impl Pixels {
    /// `None` if there are no pixels, or not as many as the size says.
    #[must_use]
    pub fn new(width: u32, height: u32, rgb: Vec<u8>) -> Option<Self> {
        let expected = u64::from(width)
            .checked_mul(u64::from(height))?
            .checked_mul(3)?;
        let fits = expected > 0 && u64::try_from(rgb.len()) == Ok(expected);
        fits.then_some(Self { width, height, rgb })
    }

    #[must_use]
    pub const fn width(&self) -> u32 {
        self.width
    }

    #[must_use]
    pub const fn height(&self) -> u32 {
        self.height
    }

    #[must_use]
    pub fn rgb(&self) -> &[u8] {
        &self.rgb
    }

    /// Makes the longer side at most `longest`. Never makes a picture larger.
    #[must_use]
    pub fn shrink(self, longest: u32) -> Self {
        let (longest, now) = (longest.max(1), self.width.max(self.height));
        if now <= longest {
            return self;
        }
        let side = |side: u32| {
            let side = u64::from(side) * u64::from(longest) / u64::from(now);
            u32::try_from(side).unwrap_or(longest).max(1)
        };
        let (width, height) = (side(self.width), side(self.height));
        let mut rgb = Vec::with_capacity(size(width) * size(height) * 3);
        for y in 0..height {
            let rows = span(y, height, self.height);
            for x in 0..width {
                rgb.extend(self.average(span(x, width, self.width), rows));
            }
        }
        Self { width, height, rgb }
    }

    fn average(&self, columns: (usize, usize), rows: (usize, usize)) -> [u8; 3] {
        let mut sums = [0_u64; 3];
        for row in rows.0..rows.1 {
            let start = row * size(self.width);
            let line = &self.rgb[(start + columns.0) * 3..(start + columns.1) * 3];
            for pixel in line.as_chunks::<3>().0 {
                for (sum, value) in sums.iter_mut().zip(pixel) {
                    *sum += u64::from(*value);
                }
            }
        }
        let count = ((columns.1 - columns.0) * (rows.1 - rows.0)) as u64;
        sums.map(|sum| u8::try_from((sum + count / 2) / count).unwrap_or(u8::MAX))
    }

    /// Turns the picture upright.
    #[must_use]
    pub fn turn(self, turn: Turn) -> Self {
        if turn == Turn::None {
            return self;
        }
        let (width, height) = if turn.swaps_sides() {
            (self.height, self.width)
        } else {
            (self.width, self.height)
        };
        let before = (size(self.width), size(self.height));
        let mut rgb = Vec::with_capacity(self.rgb.len());
        for y in 0..size(height) {
            for x in 0..size(width) {
                let (column, row) = turn.origin((x, y), before);
                let start = (row * before.0 + column) * 3;
                rgb.extend_from_slice(&self.rgb[start..start + 3]);
            }
        }
        Self { width, height, rgb }
    }
}

const fn size(side: u32) -> usize {
    side as usize
}

/// The pixels of a side that become one pixel. Never empty.
fn span(position: u32, new: u32, old: u32) -> (usize, usize) {
    let edge = |position: u32| {
        let edge = u64::from(position) * u64::from(old) / u64::from(new);
        usize::try_from(edge).unwrap_or(usize::MAX)
    };
    let start = edge(position);
    (start, edge(position + 1).max(start + 1))
}

#[cfg(test)]
mod tests {
    use super::{Pixels, Turn};
    use alloc::vec;
    use alloc::vec::Vec;

    /// One grey pixel for each number.
    fn grey(width: u32, numbers: &[u8]) -> Pixels {
        let rgb: Vec<u8> = numbers.iter().flat_map(|number| [*number; 3]).collect();
        let height = u32::try_from(numbers.len()).expect("few") / width;
        Pixels::new(width, height, rgb).expect("the size fits")
    }

    #[test]
    fn a_false_size_is_refused() {
        assert_eq!(Pixels::new(0, 0, vec![]), None);
        assert_eq!(Pixels::new(2, 2, vec![0; 11]), None);
        assert_eq!(Pixels::new(2, 2, vec![0; 13]), None);
        assert_eq!(Pixels::new(u32::MAX, u32::MAX, vec![0; 3]), None);
    }

    #[test]
    fn shrinking_averages_and_never_enlarges() {
        assert_eq!(grey(2, &[0, 10, 20, 30]).shrink(1), grey(1, &[15]));
        assert_eq!(grey(4, &[0, 10, 20, 30]).shrink(2), grey(2, &[5, 25]));
        assert_eq!(grey(2, &[1, 2, 3, 4]).shrink(9), grey(2, &[1, 2, 3, 4]));
        let line = grey(1000, &[7; 1000]).shrink(10);
        assert_eq!((line.width(), line.height()), (10, 1));
    }

    #[test]
    fn photos_are_turned_upright() {
        // 1 2 3
        // 4 5 6
        let turned = |number| grey(3, &[1, 2, 3, 4, 5, 6]).turn(Turn::from_number(number));
        assert_eq!(turned(1), grey(3, &[1, 2, 3, 4, 5, 6]));
        assert_eq!(turned(2), grey(3, &[3, 2, 1, 6, 5, 4]));
        assert_eq!(turned(3), grey(3, &[6, 5, 4, 3, 2, 1]));
        assert_eq!(turned(4), grey(3, &[4, 5, 6, 1, 2, 3]));
        assert_eq!(turned(5), grey(2, &[1, 4, 2, 5, 3, 6]));
        assert_eq!(turned(6), grey(2, &[4, 1, 5, 2, 6, 3]));
        assert_eq!(turned(7), grey(2, &[6, 3, 5, 2, 4, 1]));
        assert_eq!(turned(8), grey(2, &[3, 6, 2, 5, 1, 4]));
    }
}

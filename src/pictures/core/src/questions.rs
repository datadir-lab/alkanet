// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! What the app asks the program that decodes, and what it answers. The app trusts no answer.

use crate::pixels::Pixels;
use crate::portrait::{PORTRAIT_BYTES, is_portrait};
use alloc::vec::Vec;

/// What to do with a picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    /// Encode a file of our own again, with at most this many bytes.
    Clean { most: u32 },
    /// Decode a picture from a chat. The longer side has at most this many pixels.
    Show { longest: u32 },
    /// Encode a file of our own again as our picture for contacts: upright, a square from the middle, at most
    /// 512 pixels and this many bytes (ADR-0062).
    Portrait { most: u32 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    Cleaned(Vec<u8>),
    Shown(Pixels),
    Refused(Trouble),
}

/// Why a picture cannot be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// This is no picture of a kind that we know.
    Unknown,
    TooLarge,
    /// It is damaged, or made to do damage.
    Broken,
    /// It took too long.
    Slow,
    /// The program could not be started.
    Missing,
}

const CLEAN: u8 = 1;
const SHOW: u8 = 2;
const REFUSED: u8 = 3;
const PORTRAIT: u8 = 4;
/// The kind and one number.
const HEAD: usize = 5;

impl Job {
    /// What the program reads before the picture.
    #[must_use]
    pub fn to_bytes(self) -> [u8; HEAD] {
        let (kind, number) = match self {
            Self::Clean { most } => (CLEAN, most),
            Self::Show { longest } => (SHOW, longest),
            Self::Portrait { most } => (PORTRAIT, most),
        };
        let [a, b, c, d] = number.to_be_bytes();
        [kind, a, b, c, d]
    }

    /// Splits a question into the job and the picture.
    #[must_use]
    pub fn read(question: &[u8]) -> Option<(Self, &[u8])> {
        let (head, picture) = question.split_first_chunk::<HEAD>()?;
        let [kind, number @ ..] = *head;
        let number = u32::from_be_bytes(number);
        let job = match kind {
            CLEAN => Self::Clean { most: number },
            SHOW => Self::Show { longest: number },
            PORTRAIT => Self::Portrait { most: number },
            _ => return None,
        };
        Some((job, picture))
    }

    /// The most bytes that an honest answer can have.
    #[must_use]
    pub fn longest_answer(self) -> u64 {
        match self {
            Self::Clean { most } => 1 + u64::from(most),
            Self::Portrait { most } => 1 + u64::from(most.min(PORTRAIT_BYTES)),
            Self::Show { longest } => 9 + 3 * u64::from(longest) * u64::from(longest),
        }
    }

    /// Reads an answer. Anything that does not belong to this job counts as [`Trouble::Broken`].
    ///
    /// # Errors
    /// If the program refused the picture, or its answer is not possible.
    pub fn check(self, answer: &[u8]) -> Result<Answer, Trouble> {
        let fits = u64::try_from(answer.len()).is_ok_and(|size| size <= self.longest_answer());
        let (kind, content) = answer.split_first().ok_or(Trouble::Broken)?;
        match (self, *kind) {
            (Self::Clean { .. }, CLEAN) if fits && content.starts_with(&JPEG) => {
                Ok(Answer::Cleaned(content.to_vec()))
            }
            (Self::Portrait { .. }, CLEAN) if fits && is_portrait(content) => {
                Ok(Answer::Cleaned(content.to_vec()))
            }
            (Self::Show { longest }, SHOW) if fits => {
                let pixels = read_pixels(content).ok_or(Trouble::Broken)?;
                let side = pixels.width().max(pixels.height());
                (side <= longest)
                    .then_some(Answer::Shown(pixels))
                    .ok_or(Trouble::Broken)
            }
            (_, REFUSED) => Err(match content {
                [1] => Trouble::Unknown,
                [2] => Trouble::TooLarge,
                [4] => Trouble::Missing,
                _ => Trouble::Broken,
            }),
            _ => Err(Trouble::Broken),
        }
    }
}

/// How every JPEG file begins.
const JPEG: [u8; 3] = [0xff, 0xd8, 0xff];

fn read_pixels(content: &[u8]) -> Option<Pixels> {
    let (width, content) = content.split_first_chunk::<4>()?;
    let (height, rgb) = content.split_first_chunk::<4>()?;
    let (width, height) = (u32::from_be_bytes(*width), u32::from_be_bytes(*height));
    Pixels::new(width, height, rgb.to_vec())
}

impl Answer {
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        match self {
            Self::Cleaned(picture) => [&[CLEAN], &picture[..]].concat(),
            Self::Shown(pixels) => {
                let (width, height) = (pixels.width(), pixels.height());
                let (width, height) = (width.to_be_bytes(), height.to_be_bytes());
                [&[SHOW], &width[..], &height[..], pixels.rgb()].concat()
            }
            Self::Refused(trouble) => {
                let reason = match trouble {
                    Trouble::Unknown => 1,
                    Trouble::TooLarge => 2,
                    Trouble::Broken | Trouble::Slow => 3,
                    // The program could not lock itself in (ADR-0055).
                    Trouble::Missing => 4,
                };
                [REFUSED, reason].to_vec()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Answer, Job, Trouble};
    use crate::pixels::Pixels;
    use alloc::vec;

    const CLEAN: Job = Job::Clean { most: 5 };
    const SHOW: Job = Job::Show { longest: 2 };

    fn shown(width: u32, height: u32) -> Answer {
        let rgb = vec![9; (width * height * 3) as usize];
        Answer::Shown(Pixels::new(width, height, rgb).expect("the size fits"))
    }

    #[test]
    fn questions_and_answers_survive() {
        for job in [CLEAN, SHOW] {
            let question = [&job.to_bytes()[..], b"picture"].concat();
            assert_eq!(Job::read(&question), Some((job, &b"picture"[..])));
        }
        assert_eq!(Job::read(b"\x09\0\0\0\0picture"), None);
        let cleaned = Answer::Cleaned(vec![0xff, 0xd8, 0xff, 1, 2]);
        assert_eq!(CLEAN.check(&cleaned.to_bytes()), Ok(cleaned));
        assert_eq!(SHOW.check(&shown(2, 1).to_bytes()), Ok(shown(2, 1)));
        let refused = Answer::Refused(Trouble::TooLarge).to_bytes();
        assert_eq!(SHOW.check(&refused), Err(Trouble::TooLarge));
        let missing = Answer::Refused(Trouble::Missing).to_bytes();
        assert_eq!(CLEAN.check(&missing), Err(Trouble::Missing));
    }

    #[test]
    fn a_dishonest_answer_is_refused() {
        let too_large = Answer::Cleaned(vec![0xff, 0xd8, 0xff, 1, 2, 3]).to_bytes();
        let no_picture = Answer::Cleaned(vec![1, 2, 3]).to_bytes();
        for answer in [&too_large, &no_picture, &shown(1, 1).to_bytes(), &vec![]] {
            assert_eq!(CLEAN.check(answer), Err(Trouble::Broken), "{answer:?}");
        }
        let mut false_size = shown(2, 2).to_bytes();
        false_size[4] = 1;
        for answer in [&shown(3, 1).to_bytes(), &false_size, &vec![2, 0, 0]] {
            assert_eq!(SHOW.check(answer), Err(Trouble::Broken), "{answer:?}");
        }
    }
}

// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A painted garden instead of a photo.

use crate::pretended::Pretended;
use alkanet_messaging_core::Message;
use alkanet_messaging_ui::{Account, Album, ChatId, FaceChoice, Look, Size};
use alkanet_pictures_core::Trouble;
use std::path::Path;

const WIDTH: i32 = 800;
const HEIGHT: i32 = 600;

fn is_in(circle: (i32, i32, i32), x: i32, y: i32) -> bool {
    let (across, down) = (x - circle.0, y - circle.1);
    across * across + down * down < circle.2 * circle.2
}

/// Tomatoes on a hill below the evening sun.
fn colour(x: i32, y: i32) -> [i32; 3] {
    let hill = 380 + (x - 300) * (x - 300) / 2400;
    let tomatoes = [
        (180, 470, 46),
        (290, 510, 54),
        (410, 480, 42),
        (560, 530, 50),
    ];
    if let Some(tomato) = tomatoes.into_iter().find(|tomato| is_in(*tomato, x, y)) {
        let shine = (tomato.1 - y) / 2;
        return [205 + shine, 60 + shine, 45 + shine];
    }
    if y > hill {
        return [
            60 - (y - hill) / 8,
            130 - (y - hill) / 5,
            70 - (y - hill) / 8,
        ];
    }
    if is_in((590, 170, 62), x, y) {
        return [255, 236, 170];
    }
    [110 + y / 3, 150 + y / 6, 215 - y / 6]
}

fn garden() -> Look {
    let places = (0..HEIGHT).flat_map(|y| (0..WIDTH).map(move |x| (x, y)));
    let byte = |value: i32| u8::try_from(value.clamp(0, 255)).unwrap_or(u8::MAX);
    let rgba = places.flat_map(|(x, y)| {
        let [red, green, blue] = colour(x, y).map(byte);
        [red, green, blue, u8::MAX]
    });
    let (width, height) = (WIDTH.unsigned_abs(), HEIGHT.unsigned_abs());
    Look::Ready(rune::Pixels::from_rgba(width, height, rgba.collect()))
}

/// A painted person instead of a photo: a head and shoulders before a coloured wall.
fn person(wall: [i32; 3], hair: [i32; 3]) -> Look {
    const SIDE: i32 = 128;
    let places = (0..SIDE).flat_map(|y| (0..SIDE).map(move |x| (x, y)));
    let byte = |value: i32| u8::try_from(value.clamp(0, 255)).unwrap_or(u8::MAX);
    let colour = |x: i32, y: i32| {
        if is_in((64, 150, 52), x, y) {
            [70, 90, 140]
        } else if is_in((64, 60, 30), x, y) {
            if y < 44 { hair } else { [232, 190, 160] }
        } else {
            wall.map(|part| part - y / 4)
        }
    };
    let rgba = places.flat_map(|(x, y)| {
        let [red, green, blue] = colour(x, y).map(byte);
        [red, green, blue, u8::MAX]
    });
    let side = SIDE.unsigned_abs();
    Look::Ready(rune::Pixels::from_rgba(side, side, rgba.collect()))
}

impl Pretended {
    /// A file that was no picture was chosen as ours.
    pub fn with_face_trouble() -> Self {
        Self {
            face_choice: Some(FaceChoice::Failed(Trouble::Unknown)),
            ..Self::default()
        }
    }
}

impl Album for Pretended {
    fn face(&self, chat: ChatId, _: u64) -> Option<Look> {
        (chat == crate::pretended::chat_id(1))
            .then(|| person([120, 190, 170], [60, 40, 30]))
            .or_else(|| {
                (chat == crate::pretended::chat_id(5))
                    .then(|| person([230, 200, 120], [20, 20, 20]))
            })
    }

    fn own_face(&self, _: Account) -> Option<Look> {
        (!self.has_no_face).then(|| person([200, 170, 220], [150, 80, 40]))
    }

    fn picture_version(&self, _: Account) -> u64 {
        2
    }

    fn face_choice(&self, _: Account) -> Option<FaceChoice> {
        self.face_choice
    }

    fn look(&self, _: ChatId, _: &Message, _: Size) -> Look {
        garden()
    }

    fn looks(&self) -> u64 {
        0
    }

    fn choose(&mut self, file: &Path) {
        let is_picture = file.extension().is_some_and(|kind| kind == "jpg");
        self.chosen = Some(if is_picture {
            garden()
        } else {
            Look::Never(Trouble::Unknown)
        });
    }

    fn chosen(&self) -> Option<Look> {
        self.chosen.clone()
    }

    fn put_back(&mut self) {
        self.chosen = None;
    }

    fn send_chosen(&mut self, _: ChatId, _: bool) -> Result<(), String> {
        Ok(())
    }
}

/// Our own page, for pictures of how choosing our picture goes.
pub mod own_face {
    use crate::pretended::Pretended;
    use crate::scenes::me_with;
    use alkanet_messaging_ui::Screen;

    pub fn none(screen: &mut Screen) {
        me_with(screen, || Pretended {
            has_no_face: true,
            ..Pretended::default()
        });
    }

    pub fn trouble(screen: &mut Screen) {
        me_with(screen, Pretended::with_face_trouble);
    }
}

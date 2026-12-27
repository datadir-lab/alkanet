// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Names prove nothing. This makes them harmless to show, and finds those that could be mistaken for others.

use alloc::borrow::ToOwned;
use alloc::string::String;
use alloc::vec::Vec;

/// Characters that look like others, one line for each plain letter or digit.
const LOOKALIKES: &str = include_str!("lookalikes.txt");
/// The longest name in characters.
const LONGEST: usize = 64;
/// Accents that may follow each other. More of them would cover other lines.
const MARKS: usize = 2;
/// Words that make a name look like it belongs to us.
const OFFICIAL: [&str; 12] = [
    "alkanet",
    "admin",
    "administrator",
    "helpdesk",
    "moderator",
    "official",
    "security",
    "service",
    "staff",
    "support",
    "system",
    "verification",
];

/// Why a name could mislead someone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Doubt {
    /// It could be mistaken for the contact with this name.
    Resembles(String),
    /// It sounds like support or staff, which Alkanet does not have in chats.
    Official,
}

/// Removes what cannot be seen, changes the direction of text, or starts a new line, and shortens the rest.
pub fn tidy(name: &str) -> String {
    let mut marks = 0;
    let visible = name.chars().filter(|letter| {
        marks = if is_mark(*letter) { marks + 1 } else { 0 };
        !is_hidden(*letter) && marks <= MARKS
    });
    let visible: String = visible.collect();
    let words: Vec<&str> = visible.split_whitespace().collect();
    let short: String = words.join(" ").chars().take(LONGEST).collect();
    short.trim().to_owned()
}

const fn is_mark(letter: char) -> bool {
    matches!(letter, '\u{300}'..='\u{36F}' | '\u{483}'..='\u{489}' | '\u{1AB0}'..='\u{1AFF}'
        | '\u{1DC0}'..='\u{1DFF}' | '\u{20D0}'..='\u{20FF}' | '\u{FE20}'..='\u{FE2F}')
}

fn is_hidden(letter: char) -> bool {
    let shown_as_nothing = matches!(letter, '\u{AD}' | '\u{34F}' | '\u{61C}' | '\u{115F}' | '\u{1160}'
        | '\u{17B4}' | '\u{17B5}' | '\u{180B}'..='\u{180F}' | '\u{200B}'..='\u{200F}'
        | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{2800}' | '\u{3164}'
        | '\u{FE00}'..='\u{FE0F}' | '\u{FEFF}' | '\u{FFA0}' | '\u{FFF0}'..='\u{FFFC}'
        | '\u{1D173}'..='\u{1D17A}' | '\u{E0000}'..='\u{E0FFF}');
    shown_as_nothing || (letter.is_control() && !letter.is_whitespace())
}

/// What a name looks like at a glance, as it is and in small letters. Some letters look like another one only
/// in one of the two.
pub struct Look([Vec<String>; 2]);

impl Look {
    pub fn of(name: &str) -> Self {
        let name = tidy(name);
        Self([words(&name), words(&name.to_lowercase())])
    }

    /// Whether this could be mistaken for `other`: it looks the same, or has all of its words and more.
    pub fn resembles(&self, other: &Self) -> bool {
        let similar = |(ours, theirs): (&Vec<String>, &Vec<String>)| {
            let same = ours.concat() == theirs.concat();
            !theirs.is_empty() && (same || theirs.iter().all(|word| ours.contains(word)))
        };
        self.0.iter().zip(&other.0).any(similar)
    }

    pub fn is_official(&self) -> bool {
        OFFICIAL.iter().any(|word| self.resembles(&Self::of(word)))
    }
}

fn words(name: &str) -> Vec<String> {
    let visible: String = name.chars().filter(|letter| !is_mark(*letter)).collect();
    let words = visible.split(|letter: char| !letter.is_alphanumeric());
    let words = words.map(|word| word.chars().flat_map(plain).collect());
    words.filter(|word: &String| !word.is_empty()).collect()
}

/// The plain letters that this one looks like.
fn plain(letter: char) -> Vec<char> {
    let listed = || {
        let lines = LOOKALIKES.lines().filter(|line| !line.starts_with('#'));
        let mut pairs = lines.filter_map(|line| line.split_once(' '));
        let found = pairs.find(|(_, others)| others.contains(letter));
        found.map(|(plain, _)| plain.chars().collect::<Vec<_>>())
    };
    let plain = if letter.is_ascii() { None } else { listed() };
    let plain = plain.unwrap_or_else(|| letter.to_lowercase().collect());
    let simpler = plain.into_iter().flat_map(|letter| match letter {
        'i' | '1' => "l".chars().collect(),
        '0' => "o".chars().collect(),
        'm' => "rn".chars().collect(),
        'w' => "vv".chars().collect(),
        other => Vec::from([other]),
    });
    simpler.collect()
}

#[cfg(test)]
mod tests {
    use super::{LONGEST, Look, tidy};
    use alloc::vec::Vec;

    fn resembles(name: &str, other: &str) -> bool {
        Look::of(name).resembles(&Look::of(other))
    }

    #[test]
    fn names_that_look_like_a_contact_are_noticed() {
        let copies = [
            ("ben", "Ben"),
            ("BEN", "Ben"),
            (" B e n ", "Ben"),
            ("Веn", "Ben"),
            ("𝐁𝐞𝐧", "Ben"),
            ("Ｂｅｎ", "Ben"),
            ("Bén", "Ben"),
            ("Be\u{301}n", "Ben"),
            ("Be\u{200B}n", "Ben"),
            ("\u{202E}Ben", "Ben"),
            ("Ben.", "Ben"),
            ("Ben 🌿", "Ben"),
            ("Ben (new phone)", "Ben"),
            ("Novakova, Ana", "Ana Nováková"),
            ("Аnа", "Ana"),
            ("ALlCE", "Alice"),
            ("A1ice", "Alice"),
            ("Εleni", "Eleni"),
            ("Torn", "Tom"),
            ("VViktor", "Wiktor"),
            ("Bob0", "BobO"),
            ("Οльга", "Ольга"),
            ("ΕΛΕΝΗ", "Ελενη"),
            ("ОЛЬГА", "Ольга"),
        ];
        for (name, contact) in copies {
            assert!(resembles(name, contact), "{name} looks like {contact}");
        }
    }

    /// Too many warnings would teach people to ignore them.
    #[test]
    fn different_people_do_not_cause_warnings() {
        let people = "Ana,Ben,Chidi,Dana,Hana,Anna,Jan,Jana,Mária,Marta,Omar,Amar,Olga,Ольга,Олег,Иван,Инна,Анна,\
            Елена,Γιώργος,Ελένη,محمد,أحمد,مريم,דוד,שרה,王伟,王芳,李娜,김민준,김서연,さくら,はると,अनिल,अनिता,\
            Nguyễn Anh,Nguyễn Bình,Zoë,Lars,Lara,Tim,Tom,Iva,Ivo";
        let people: Vec<&str> = people.split(',').collect();
        for (index, one) in people.iter().enumerate() {
            for other in &people[index + 1..] {
                let found = resembles(one, other) || resembles(other, one);
                assert!(!found, "{one} and {other}");
            }
            assert!(!Look::of(one).is_official(), "{one}");
        }
        assert!(!resembles("🌿", "🌻"), "there is nothing to compare");
        assert!(!resembles("Ana", "Ana Nováková"), "it claims less");
    }

    #[test]
    fn names_that_sound_like_staff_are_noticed() {
        for name in [
            "Alkanet Support",
            "SUPP0RT",
            "Ѕесurity team",
            "Alkanet",
            "аdmin",
            "Official-Help",
        ] {
            assert!(Look::of(name).is_official(), "{name}");
        }
        assert!(!Look::of("Ben from the garden").is_official());
    }

    #[test]
    fn a_name_cannot_hide_reverse_or_break_text() {
        assert_eq!(tidy("Ben\u{202E}nimda\u{202C}"), "Bennimda");
        assert_eq!(tidy("Ben\nAna accepted you"), "Ben Ana accepted you");
        assert_eq!(tidy(" \u{200B}\u{FEFF}\u{3164}\t"), "");
        assert_eq!(tidy("\u{1b}[2JBen\u{7}\0"), "[2JBen");
        assert_eq!(
            tidy("e\u{301}\u{301}\u{301}\u{301}\u{301}").chars().count(),
            3
        );
        assert_eq!(tidy(&"x".repeat(10_000)).len(), LONGEST);
        assert_eq!(tidy("Žofia Nováková"), "Žofia Nováková");
    }
}

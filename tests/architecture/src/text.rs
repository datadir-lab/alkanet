// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Finds texts for people that are written in the code instead of a language file.

/// Texts in the code of a screen that look like words for people. Keys and settings are in small letters without
/// spaces, or in capitals.
#[must_use]
pub fn texts_in_code(source: &str) -> Vec<String> {
    let code: String = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .filter(|line| !line.contains(".expect("))
        .flat_map(|line| [line, "\n"])
        .collect();
    let mut found = Vec::new();
    let mut rest = code.as_str();
    while let Some((_, after)) = rest.split_once('"') {
        let end = end_of_text(after);
        if is_for_people(&after[..end]) {
            found.push(after[..end].to_owned());
        }
        rest = after.get(end + 1..).unwrap_or_default();
    }
    found
}

fn end_of_text(after: &str) -> usize {
    let mut is_escaped = false;
    for (index, letter) in after.char_indices() {
        match letter {
            _ if is_escaped => is_escaped = false,
            '\\' => is_escaped = true,
            '"' => return index,
            _ => {}
        }
    }
    after.len()
}

fn is_for_people(text: &str) -> bool {
    let has_word = |part: &str| part.chars().filter(|letter| letter.is_alphabetic()).count() >= 2;
    let words = text.split_whitespace().filter(|part| has_word(part));
    let has_small = text.contains(char::is_lowercase);
    let has_large = text.contains(char::is_uppercase);
    has_small && (words.count() > 1 || has_large)
}

/// The keys of a language file that have a text. The file has one key in each line.
#[must_use]
pub fn keys(language: &str) -> Vec<String> {
    let entry = |line: &str| {
        let (key, text) = line.trim().split_once("\": \"")?;
        let is_empty = text
            .trim_end_matches(',')
            .trim_end_matches('"')
            .trim()
            .is_empty();
        (!is_empty).then(|| key.trim_start_matches('"').to_owned())
    };
    language.lines().filter_map(entry).collect()
}

#[cfg(test)]
mod tests {
    use super::{keys, texts_in_code};

    #[test]
    fn words_for_people_are_found() {
        let source = r#"
            // "A comment"
            button("start", "Start");
            note("you \"can\" write");
            text(tr!("start.title")).key("start-form");
            env("ALKANET_TOR_PORT"); format!("problem-{}", key); text("?");
            spec("text-full").expect("It is there");
        "#;
        assert_eq!(texts_in_code(source), ["Start", r#"you \"can\" write"#]);
    }

    #[test]
    fn empty_texts_count_as_missing() {
        let language = "{\n  \"a.b\": \"One\",\n  \"a.c\": \"\",\n  \"a.d\": \"Two\"\n}";
        assert_eq!(keys(language), ["a.b", "a.d"]);
    }
}

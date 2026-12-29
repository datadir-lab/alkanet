// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Proves the commit checker with the shared cases in `docs/guardrails/commit-vectors.json`.
//! The file is JSON. xtask uses only the standard library, so this reads just what the file needs.

use super::commit::{check_landed, check_message, check_title};

#[derive(Debug)]
enum Json {
    Text(String),
    List(Vec<Json>),
    Object(Vec<(String, Json)>),
    Other,
}

impl Json {
    fn get(&self, key: &str) -> &Self {
        let Self::Object(fields) = self else {
            panic!("not an object: {key}")
        };
        &fields.iter().find(|(name, _)| name == key).expect(key).1
    }

    fn items(&self) -> &[Self] {
        let Self::List(items) = self else {
            panic!("not a list")
        };
        items
    }

    fn text(&self) -> &str {
        match self {
            Self::Text(text) => text,
            Self::List(items) => items[0].text(),
            _ => panic!("not a text"),
        }
    }
}

struct Reader<'a> {
    rest: std::iter::Peekable<std::str::Chars<'a>>,
}

impl Reader<'_> {
    fn skip_space(&mut self) {
        while self.rest.next_if(|c| c.is_whitespace()).is_some() {}
    }

    fn value(&mut self) -> Json {
        self.skip_space();
        match self.rest.next() {
            Some('"') => Json::Text(self.text()),
            Some('[') => Json::List(self.many(']', Self::value)),
            Some('{') => Json::Object(self.many('}', Self::field)),
            _ => {
                while self.rest.next_if(|c| c.is_alphanumeric()).is_some() {}
                Json::Other
            }
        }
    }

    fn field(&mut self) -> (String, Json) {
        self.skip_space();
        assert_eq!(self.rest.next(), Some('"'), "a field name");
        let name = self.text();
        self.skip_space();
        assert_eq!(self.rest.next(), Some(':'), "a colon after {name}");
        (name, self.value())
    }

    fn many<T>(&mut self, end: char, item: fn(&mut Self) -> T) -> Vec<T> {
        let mut items = Vec::new();
        loop {
            self.skip_space();
            if self.rest.next_if_eq(&end).is_some() {
                return items;
            }
            items.push(item(self));
            self.skip_space();
            self.rest.next_if_eq(&',');
        }
    }

    fn text(&mut self) -> String {
        let mut text = String::new();
        while let Some(character) = self.rest.next() {
            match character {
                '"' => return text,
                '\\' => text.push(match self.rest.next() {
                    Some('n') => '\n',
                    Some('t') => '\t',
                    Some(other) => other,
                    None => break,
                }),
                other => text.push(other),
            }
        }
        panic!("a text does not end")
    }
}

fn cases() -> Json {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../docs/guardrails/commit-vectors.json"
    );
    let file = std::fs::read_to_string(path).expect(path);
    Reader {
        rest: file.chars().peekable(),
    }
    .value()
}

type Check = fn(&str) -> Result<(), String>;

#[test]
fn commits_match_the_shared_vectors() {
    let cases = cases();
    // The shared cases describe the strict rules: the key in a title is required there.
    let checks: [(&str, Check); 3] = [
        ("commit", check_message),
        ("pr_title", |title| check_title(title, true)),
        ("main_commit", check_landed),
    ];
    let mut failures = Vec::new();
    let mut count = 0;
    for (section, check) in checks {
        for case in cases.get(section).get("valid").items() {
            count += 1;
            if let Err(error) = check(case.text()) {
                failures.push(format!("{section}: rejected {:?}: {error}", case.text()));
            }
        }
        for case in cases.get(section).get("invalid").items() {
            count += 1;
            if check(case.text()).is_ok() {
                failures.push(format!("{section}: accepted {:?}", case.text()));
            }
        }
    }
    assert!(
        count >= 53,
        "ADR-0050: the shared file has {count} cases, expected 53 or more"
    );
    assert!(failures.is_empty(), "ADR-0050:\n{}", failures.join("\n"));
}

// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Finds secret types that can be copied or printed, see ADR-0063.

/// Public types whose names sound secret, but that hold only public values.
pub const PUBLIC_KEYS: [(&str, &str); 3] = [
    (
        "Identity",
        "the public identity key of a device, which others need",
    ),
    (
        "PublicKey",
        "the hash of the public keys of an account, which others need",
    ),
    (
        "RelayKey",
        "the public key of a relay, which is part of its address",
    ),
];

/// Whole words of a type name, so that `AnswerKey` counts and `Keychain` does not.
const SECRET_WORDS: [&str; 5] = ["Key", "Keys", "Secret", "Secrets", "Signing"];
const FORBIDDEN: [&str; 3] = ["Clone", "Copy", "Debug"];

/// Each public type in `source` whose name sounds secret and that derives `Clone`, `Copy` or `Debug`, with
/// what it derives.
#[must_use]
pub fn copyable_secrets(source: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut derives = String::new();
    let mut in_derive = false;
    for line in source.lines().map(str::trim) {
        if in_derive || line.starts_with("#[derive(") {
            derives.push_str(line);
            in_derive = !line.contains(")]");
        } else if let Some(name) = public_type(line) {
            found.extend(forbidden(name, &derives).map(|derive| (name.to_owned(), derive)));
            derives.clear();
        } else if !(line.starts_with("#[") || line.starts_with("///")) {
            derives.clear();
        }
    }
    found
}

fn public_type(line: &str) -> Option<&str> {
    let rest = line
        .strip_prefix("pub struct ")
        .or_else(|| line.strip_prefix("pub enum "))?;
    let end = rest
        .find(|c: char| !c.is_alphanumeric() && c != '_')
        .unwrap_or(rest.len());
    Some(&rest[..end])
}

fn forbidden<'a>(name: &str, derives: &'a str) -> impl Iterator<Item = String> + 'a {
    let sounds_secret = words(name).any(|word| SECRET_WORDS.contains(&word));
    let is_public = PUBLIC_KEYS.iter().any(|(public, _)| *public == name);
    let words = derives.split(|c: char| !c.is_alphanumeric());
    let listed = move |word: &&str| FORBIDDEN.contains(word);
    words
        .filter(listed)
        .filter(move |_| sounds_secret && !is_public)
        .map(str::to_owned)
}

/// The words of a name in `UpperCamelCase`: `SigningKey` is `Signing` and `Key`.
fn words(name: &str) -> impl Iterator<Item = &str> {
    let starts = name.char_indices().filter(|(_, c)| c.is_ascii_uppercase());
    let mut starts: Vec<usize> = starts.map(|(index, _)| index).collect();
    if starts.first() != Some(&0) {
        starts.insert(0, 0);
    }
    let ends = starts.clone().into_iter().skip(1).chain([name.len()]);
    starts
        .into_iter()
        .zip(ends)
        .map(|(start, end)| &name[start..end])
}

#[cfg(test)]
mod tests {
    use super::copyable_secrets;

    #[test]
    fn finds_secrets_that_can_be_copied_or_printed() {
        let source = "/// A key.\n#[derive(Clone, Debug)]\npub struct AnswerKey([u8; 32]);\n\
                      #[derive(\n    Copy,\n)]\npub enum SigningPart { A }\n\
                      #[derive(PartialEq)]\npub struct SecretBox(u8);";
        let found = copyable_secrets(source);
        let names: Vec<_> = found
            .iter()
            .map(|(name, derive)| format!("{name} {derive}"))
            .collect();
        assert_eq!(
            names,
            ["AnswerKey Clone", "AnswerKey Debug", "SigningPart Copy"]
        );
    }

    #[test]
    fn lets_public_keys_and_other_types_be_copied() {
        let source = "#[derive(Clone, Copy, Debug)]\npub struct RelayKey(pub [u8; 32]);\n\
                      #[derive(Clone, Copy, Debug)]\npub struct Drawer([u8; 16]);\n\
                      #[derive(Clone)]\nstruct PrivateKey;\n\
                      #[derive(Clone)]\nconst X: u8 = 1;\npub struct SigningKey;\n\
                      #[derive(Clone, Copy, Debug)]\npub enum KeychainError { Missing }\n\
                      #[derive(Clone)]\npub struct Keychain;";
        assert_eq!(copyable_secrets(source), Vec::<(String, String)>::new());
    }
}

// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Rules that keep I/O out of `core`, and readable messages away from what carries them.

use crate::adr::defines_test;
use crate::slice::Place;

/// Slices that carry messages without being able to read them.
const CARRIERS: [&str; 4] = ["envelope", "crypto", "routes", "relays"];

/// Parts of names that cryptographic crates have.
const CRYPTOGRAPHIC: [&str; 20] = [
    "aes",
    "argon2",
    "blake",
    "chacha",
    "crypto",
    "curve25519",
    "dalek",
    "ed25519",
    "hkdf",
    "hmac",
    "hpke",
    "libcrux",
    "libsignal",
    "mldsa",
    "openssl",
    "poly1305",
    "ring",
    "sha2",
    "sha3",
    "x25519",
];

/// Whether an outside crate does cryptography, judged by its name.
#[must_use]
pub fn is_cryptographic(name: &str) -> bool {
    let words = |part: &&str| name.split(['-', '_']).any(|word| word == *part);
    let long = |part: &&str| part.len() > 4 && name.contains(*part);
    !name.starts_with("alkanet-") && CRYPTOGRAPHIC.iter().any(|part| words(part) || long(part))
}

/// Whether a crate only carries messages.
#[must_use]
pub fn is_carrier(place: &Place) -> bool {
    let relay_app = place.slice == "apps" && place.part == "relay";
    relay_app || CARRIERS.contains(&place.slice.as_str())
}

/// Whether a dependency keeps a carrier away from readable messages.
#[must_use]
pub fn keeps_messages_sealed(from: &Place, to: &Place) -> bool {
    !is_carrier(from) || is_carrier(to) || to.slice == "design"
}

/// Whether source code can reach files, directly or through a database.
#[must_use]
pub fn touches_files(source: &str) -> bool {
    let code = source.lines().map(str::trim);
    let code = code.filter(|line| !line.starts_with("//"));
    let reaches = |line: &str| {
        ["fs::", "::fs", "File::", "redb"]
            .iter()
            .any(|part| line.contains(part))
    };
    code.into_iter().any(reaches)
}

/// Whether the root file of a `core` crate leaves out the standard library.
#[must_use]
pub fn is_no_std(root_file: &str) -> bool {
    root_file.lines().any(|line| line == "#![no_std]")
}

/// Whether a file brings the standard library back outside of tests.
#[must_use]
pub fn restores_std(source: &str) -> bool {
    let mut previous = "";
    for line in source.lines().map(str::trim) {
        if line.contains("extern crate std") && previous != "#[cfg(test)]" {
            return true;
        }
        previous = line;
    }
    false
}

/// The names that no source defines as a test.
#[must_use]
pub fn missing_tests<'a>(sources: &[(String, String)], names: &[&'a str]) -> Vec<&'a str> {
    let defined = |name: &str| sources.iter().any(|(_, source)| defines_test(source, name));
    names
        .iter()
        .copied()
        .filter(|name| !defined(name))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{
        is_carrier, is_cryptographic, is_no_std, keeps_messages_sealed, missing_tests,
        restores_std, touches_files,
    };
    use crate::slice::{Place, place};

    fn at(folder: &str) -> Place {
        place(folder).unwrap()
    }

    #[test]
    fn knows_what_carries_messages() {
        for folder in ["envelope/core", "routes/adapters/tor", "apps/relay"] {
            assert!(is_carrier(&at(folder)), "{folder}");
        }
        for folder in ["messaging/core", "identity/core", "apps/desktop", "sdk"] {
            assert!(!is_carrier(&at(folder)), "{folder}");
        }
    }

    #[test]
    fn carriers_reach_only_carriers() {
        for (from, to) in [
            ("relays/core", "envelope/core"),
            ("routes/ui", "design/ui"),
            ("apps/relay", "relays/adapters/disk"),
            ("messaging/core", "identity/core"),
        ] {
            assert!(keeps_messages_sealed(&at(from), &at(to)), "{from} -> {to}");
        }
        for (from, to) in [
            ("relays/core", "messaging/core"),
            ("routes/adapters/tor", "identity/core"),
            ("crypto/core", "identity/core"),
            ("apps/relay", "sdk"),
        ] {
            assert!(!keeps_messages_sealed(&at(from), &at(to)), "{from} -> {to}");
        }
    }

    #[test]
    fn recognises_cryptography_by_name() {
        for name in [
            "libsignal-protocol",
            "ring",
            "aes-gcm",
            "ed25519-dalek",
            "signal-crypto",
            "argon2",
            "libcrux-ml-dsa",
        ] {
            assert!(is_cryptographic(name), "{name}");
        }
        for name in [
            "string-cache",
            "alkanet-crypto-core",
            "caesar",
            "serde",
            "rune",
        ] {
            assert!(!is_cryptographic(name), "{name}");
        }
    }

    #[test]
    fn notices_files() {
        for source in [
            "use std::fs;\n",
            "    std::fs::write(path, text)\n",
            "let file = File::open(path);\n",
            "use redb::Database;\n",
        ] {
            assert!(touches_files(source), "{source}");
        }
        for source in ["// use std::fs;\n", "use std::io;\n", "Profile { name }\n"] {
            assert!(!touches_files(source), "{source}");
        }
    }

    #[test]
    fn core_needs_an_unconditional_no_std() {
        assert!(is_no_std("//! Docs.\n\n#![no_std]\n"));
        assert!(!is_no_std("//! Docs.\n"));
        assert!(!is_no_std("// #![no_std]\n"));
        assert!(!is_no_std("#![cfg_attr(feature = \"small\", no_std)]\n"));
    }

    #[test]
    fn std_is_only_for_tests() {
        assert!(!restores_std("#[cfg(test)]\nextern crate std;\n"));
        assert!(!restores_std("extern crate alloc;\n"));
        assert!(restores_std("extern crate std;\n"));
        assert!(restores_std("pub extern crate std as other;\n"));
        assert!(restores_std("#[cfg(feature = \"x\")]\nextern crate std;\n"));
    }

    #[test]
    fn names_missing_tests() {
        let sources = [("a.rs".to_owned(), "#[test]\nfn waits() {".to_owned())];
        assert_eq!(missing_tests(&sources, &["waits", "keeps"]), ["keeps"]);
    }
}

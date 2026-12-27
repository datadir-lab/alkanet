// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Turns the language files into Rust, so that a wrong key does not build. See ADR-0034.

use rune_i18n::codegen::{Options, Pseudo, PseudoMode, generate_with};
use std::fs;
use std::io::{Error, Result};
use std::path::Path;

fn main() -> Result<()> {
    let folder = std::env::var_os("OUT_DIR").ok_or_else(|| Error::other("Cargo sets OUT_DIR"))?;
    // A pretended language with longer texts in brackets, which is not in releases.
    let pretended = Pseudo {
        en_xa: true,
        ar_xb: false,
        mode: PseudoMode::DebugOnly,
    };
    let options = Options::new().with_pseudo(pretended);
    let folder = Path::new(&folder);
    generate_with(Path::new("locales"), folder, options)?;
    let generated = folder.join("i18n.rs");
    let source = fs::read_to_string(&generated)?;
    fs::write(generated, grouped(&source))
}

/// Writes long numbers as `4_294_967_295`, because our lints also read generated code.
fn grouped(source: &str) -> String {
    let mut grouped = String::with_capacity(source.len());
    for line in source.split_inclusive('\n') {
        if line.contains(['"', '\\']) {
            grouped.push_str(line);
            continue;
        }
        for (index, letter) in line.char_indices() {
            let rest = &line[index..];
            let left = rest.find(|next: char| !next.is_ascii_digit());
            let left = left.unwrap_or(rest.len());
            let follows_digit = line[..index].ends_with(|last: char| last.is_ascii_digit());
            if follows_digit && left > 0 && left % 3 == 0 {
                grouped.push('_');
            }
            grouped.push(letter);
        }
    }
    grouped
}

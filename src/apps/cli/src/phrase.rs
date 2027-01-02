// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The recovery phrase: shown once when the account is made, checked with three words, and shown again only after
//! the passphrase. Never copied anywhere: the words go to the screen and nowhere else (T40, T44).

use alkanet_crypto_core::Sessions;
use alkanet_crypto_signal::SystemRandom;
use alkanet_crypto_vault::PassphraseVault;
use alkanet_identity_core::NotWritten;
use alkanet_messaging_core::Client;
use alkanet_messaging_driver::Device;
use std::io::{self, Write};
use zeroize::Zeroizing;

pub const WARNING: &str = "Write these 12 words on paper. Alkanet never asks for them outside of recovery. \
Never type them into a chat, a website or a support request.";
pub const REMINDER: &str =
    "Your recovery phrase is not written down yet. Type `phrase` to do it now.";
/// Clears the screen and the scrollback, and moves to the top. Terminals that do not know it keep the words.
pub const CLEAR: &str = "\x1b[2J\x1b[3J\x1b[H";
const CLEARED: &str = "note: the words are cleared from this window. A terminal may still keep them, \
for example in a log or a recording.";
const LATER: &str =
    "the phrase stays on this device, sealed with your passphrase, until you type `phrase`.";
const WRITTEN: &str =
    "the phrase is written down. This device no longer holds it: only your paper does.";
const WRONG: &str = "error a word is wrong. Nothing changed. Try again with other words.";
const GONE: &str = "the phrase is written down already. No device holds it.";
const PASSPHRASE: &str = "passphrase, to show the words again (it stays visible here):";
const TRIES: usize = 3;

/// The next line that the person typed, or `None` at the end.
pub type Lines<'a> = &'a mut dyn FnMut() -> Option<Zeroizing<String>>;

/// What the check needs from a client, held directly or by a running device.
pub trait Holder {
    fn words(&mut self) -> Option<Zeroizing<String>>;
    fn ask(&mut self) -> Option<[usize; 3]>;
    /// # Errors
    /// See [`NotWritten`].
    fn answer(&mut self, typed: [&str; 3]) -> Result<(), NotWritten>;
}

impl<S: Sessions> Holder for Client<S> {
    fn words(&mut self) -> Option<Zeroizing<String>> {
        self.phrase().map(alkanet_identity_core::Phrase::words)
    }

    fn ask(&mut self) -> Option<[usize; 3]> {
        self.ask_phrase(&mut SystemRandom)
    }

    fn answer(&mut self, typed: [&str; 3]) -> Result<(), NotWritten> {
        self.answer_phrase(typed, &mut SystemRandom)
    }
}

impl<S: Sessions + Send + 'static> Holder for &Device<S> {
    fn words(&mut self) -> Option<Zeroizing<String>> {
        self.act(|client, _| client.words())
    }

    fn ask(&mut self) -> Option<[usize; 3]> {
        self.act(|client, moment| client.ask_phrase(moment.random))
    }

    fn answer(&mut self, typed: [&str; 3]) -> Result<(), NotWritten> {
        self.act(|client, moment| client.answer_phrase(typed, moment.random))
    }
}

/// The saved keys, locked with the passphrase, to check it again before the words are shown.
pub struct Guard(pub Vec<u8>);

impl Guard {
    /// Asks for the passphrase, at most three times.
    ///
    /// # Errors
    /// If the output cannot be written.
    pub fn admits(&self, lines: Lines<'_>, out: &mut dyn Write) -> io::Result<bool> {
        for _ in 0..TRIES {
            writeln!(out, "{PASSPHRASE}")?;
            let Some(passphrase) = lines() else {
                return Ok(false);
            };
            if PassphraseVault::unlock(&self.0, passphrase.trim_end()).is_ok() {
                return Ok(true);
            }
            writeln!(out, "error the passphrase is wrong")?;
        }
        writeln!(
            out,
            "error three wrong passphrases. Type `phrase` to try again."
        )?;
        Ok(false)
    }
}

/// Shows the words with the warning, asks for three of them, and clears the screen afterwards.
///
/// # Errors
/// If the output cannot be written.
pub fn show(holder: &mut impl Holder, lines: Lines<'_>, out: &mut dyn Write) -> io::Result<()> {
    let Some(words) = holder.words() else {
        return writeln!(out, "{GONE}");
    };
    for (number, word) in (1..).zip(words.split(' ')) {
        writeln!(out, "{number:>4}  {word}")?;
    }
    drop(words);
    writeln!(out, "{WARNING}")?;
    check(holder, lines, out)?;
    write!(out, "{CLEAR}")?;
    writeln!(out, "{CLEARED}")
}

fn check(holder: &mut impl Holder, lines: Lines<'_>, out: &mut dyn Write) -> io::Result<()> {
    while let Some([first, second, third]) = holder.ask() {
        writeln!(
            out,
            "to prove it, type words {first}, {second} and {third}, with spaces between them, or `later`:"
        )?;
        let Some(line) = lines() else {
            return writeln!(out, "{LATER}");
        };
        if line.trim() == "later" {
            return writeln!(out, "{LATER}");
        }
        let typed: Vec<&str> = line.split_whitespace().collect();
        // Another number of words is wrong: an empty word never matches.
        let typed = match typed.as_slice() {
            [one, two, three] => [*one, *two, *three],
            _ => ["", "", ""],
        };
        match holder.answer(typed) {
            Ok(()) => return writeln!(out, "{WRITTEN}"),
            Err(NotWritten::Wrong(_)) => writeln!(out, "{WRONG}")?,
            Err(NotWritten::Nothing) => return Ok(()),
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "phrase_tests.rs"]
mod tests;

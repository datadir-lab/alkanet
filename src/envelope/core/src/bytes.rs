// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Reads and writes the few shapes that all formats here are built from.

use alloc::string::String;
use alloc::vec::Vec;

/// Why bytes are not a valid message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormatError {
    /// Written by a version that this one does not know. There is no downgrade.
    UnknownVersion(u8),
    /// Ends too early, or has something left over.
    WrongLength,
    /// Larger than the format allows.
    TooLarge,
    /// A value that must not occur, such as text that is not UTF-8.
    Invalid,
}

/// Builds a message.
#[derive(Debug, Default)]
pub struct Writer(Vec<u8>);

impl Writer {
    #[must_use]
    pub const fn new() -> Self {
        Self(Vec::new())
    }

    #[must_use]
    pub fn byte(mut self, value: u8) -> Self {
        self.0.push(value);
        self
    }

    #[must_use]
    pub fn number(mut self, value: u64) -> Self {
        self.0.extend(value.to_be_bytes());
        self
    }

    /// Bytes whose length the reader knows.
    #[must_use]
    pub fn fixed(mut self, value: &[u8]) -> Self {
        self.0.extend(value);
        self
    }

    /// Bytes with their length in front.
    ///
    /// # Panics
    /// If there are more than 4 GiB. Callers check their own, much smaller limits first.
    #[must_use]
    pub fn sized(mut self, value: &[u8]) -> Self {
        let length = u32::try_from(value.len()).expect("callers limit the size");
        self.0.extend(length.to_be_bytes());
        self.fixed(value)
    }

    #[must_use]
    pub fn finish(self) -> Vec<u8> {
        self.0
    }
}

/// Reads a message from untrusted bytes. It never panics.
#[derive(Debug)]
pub struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    #[must_use]
    pub const fn new(bytes: &'a [u8]) -> Self {
        Self(bytes)
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// # Errors
    /// If fewer than `count` bytes are left.
    pub fn take(&mut self, count: usize) -> Result<&'a [u8], FormatError> {
        let (taken, rest) = self
            .0
            .split_at_checked(count)
            .ok_or(FormatError::WrongLength)?;
        self.0 = rest;
        Ok(taken)
    }

    /// # Errors
    /// If fewer than `N` bytes are left.
    pub fn fixed<const N: usize>(&mut self) -> Result<[u8; N], FormatError> {
        self.take(N)?
            .try_into()
            .map_err(|_| FormatError::WrongLength)
    }

    /// # Errors
    /// If nothing is left.
    pub fn byte(&mut self) -> Result<u8, FormatError> {
        self.fixed::<1>().map(|[value]| value)
    }

    /// # Errors
    /// If fewer than 8 bytes are left.
    pub fn number(&mut self) -> Result<u64, FormatError> {
        self.fixed().map(u64::from_be_bytes)
    }

    /// # Errors
    /// If the announced length is not there.
    pub fn sized(&mut self) -> Result<&'a [u8], FormatError> {
        let length = u32::from_be_bytes(self.fixed()?);
        self.take(usize::try_from(length).map_err(|_| FormatError::TooLarge)?)
    }

    /// # Errors
    /// If the announced length is not there, or the bytes are not UTF-8.
    pub fn text(&mut self) -> Result<String, FormatError> {
        let bytes = self.sized()?.to_vec();
        String::from_utf8(bytes).map_err(|_| FormatError::Invalid)
    }

    /// # Errors
    /// If the version is not `known`.
    pub fn version(&mut self, known: u8) -> Result<(), FormatError> {
        match self.byte()? {
            version if version == known => Ok(()),
            version => Err(FormatError::UnknownVersion(version)),
        }
    }

    /// Everything that is left.
    #[must_use]
    pub const fn rest(self) -> &'a [u8] {
        self.0
    }

    /// # Errors
    /// If something is left over.
    pub const fn end(self) -> Result<(), FormatError> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err(FormatError::WrongLength)
        }
    }
}
pub fn utf8(bytes: &[u8]) -> Result<String, FormatError> {
    String::from_utf8(bytes.to_vec()).map_err(|_| FormatError::Invalid)
}

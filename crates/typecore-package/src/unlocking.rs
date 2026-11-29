//! What a reader is given to open a package: the password of an encrypted package, and the
//! answers to the questions an application asks before it opens a package it cannot verify or
//! that is damaged.

use std::fmt;

use typecore_model::language::Language;

/// What an application asks before it opens a package it could not read as it is, by the reason
/// the read refused it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Question {
    /// The package is encrypted and no password was given.
    Password,
    /// The password given does not open it.
    WrongPassword,
    /// The right password opened it and its integrity check is missing or does not match.
    Unverified,
    /// The package is damaged and can be repaired.
    Repair,
}

/// A calendar date a repair writes into what it makes again (the date field of a master).
///
/// The caller states it (the session's own clock, or a fixed date for a deterministic build);
/// nothing here reads the system clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RepairDate {
    pub year: i32,
    /// 1 to 12.
    pub month: u8,
    /// 1 to 31.
    pub day: u8,
}

/// What opens a package encrypted with a password: the password, and whether a package whose
/// integrity check is missing or does not match is opened anyway. PowerPoint 16.114 asks the
/// person before it opens such a package; the caller asks and sets `open_unverified` on the
/// answer.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Unlocking {
    /// The password; without one an encrypted package is refused as encrypted.
    pub password: Option<String>,
    /// Whether a package that fails its integrity check
    /// ([`CryptoError::Integrity`](crate::CryptoError::Integrity)) is opened, with a finding
    /// that says so.
    pub open_unverified: bool,
    /// Whether a damaged package is repaired as the product's application repairs it, with a
    /// finding for what was repaired.
    pub repair: bool,
    /// The language the application's interface is in, which the text of what its repair makes
    /// again is written in.
    pub language: Language,
    /// Today's date, which the date field of what the repair makes again shows: the caller's
    /// clock, or a fixed date for a build that must repeat; `None` leaves the field's text empty.
    pub today: Option<RepairDate>,
}

impl Unlocking {
    /// Unlocking with `password` alone.
    pub fn password(password: impl Into<String>) -> Self {
        Unlocking {
            password: Some(password.into()),
            open_unverified: false,
            repair: false,
            language: Language::default(),
            today: None,
        }
    }
}

impl fmt::Debug for Unlocking {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The password itself is never printed.
        f.debug_struct("Unlocking")
            .field("password", &self.password.as_ref().map(|_| "<given>"))
            .field("open_unverified", &self.open_unverified)
            .field("repair", &self.repair)
            .field("language", &self.language)
            .field("today", &self.today)
            .finish()
    }
}

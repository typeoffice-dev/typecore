//! The environment variables TypeCORE reads ([`Var`]), each by its name and by the name the
//! earlier product read, which answers for one release while the new name is unset.

use std::ffi::OsString;
use std::sync::atomic::{AtomicBool, Ordering};

/// The app font set's folder.
pub static FONTS: Var = Var::new("TYPECORE_FONTS", "SLIDEGLANCE_FONTS");
/// Set, a test that needs the app font set fails where it is missing instead of passing.
pub static REQUIRE_FONTS: Var = Var::new("TYPECORE_REQUIRE_FONTS", "SLIDEGLANCE_REQUIRE_FONTS");
/// The folder of the downloadable fonts a test reads.
pub static DFONTS: Var = Var::new("TYPECORE_DFONTS", "SLIDEGLANCE_DFONTS");

/// An environment variable by its name and the earlier name read in its place for one release,
/// with a note on standard error the first time the earlier name answers.
pub struct Var {
    /// The name it is read by.
    pub name: &'static str,
    /// The name the earlier product read it by.
    pub earlier: &'static str,
    noted: AtomicBool,
}

impl Var {
    /// The variable `name`, read by `earlier` while `name` is unset.
    #[must_use]
    pub const fn new(name: &'static str, earlier: &'static str) -> Self {
        Var {
            name,
            earlier,
            noted: AtomicBool::new(false),
        }
    }

    /// The variable's value: the name's, else the earlier name's.
    pub fn get(&self) -> Option<OsString> {
        self.pick(std::env::var_os(self.name), || {
            std::env::var_os(self.earlier)
        })
    }

    /// `now`, else `earlier`'s value, noted the first time it answers.
    fn pick(
        &self,
        now: Option<OsString>,
        earlier: impl FnOnce() -> Option<OsString>,
    ) -> Option<OsString> {
        if now.is_some() {
            return now;
        }
        let value = earlier()?;
        if !self.noted.swap(true, Ordering::Relaxed) {
            eprintln!(
                "{} is read as {} for one release; set {} instead",
                self.earlier, self.name, self.name
            );
        }
        Some(value)
    }

    /// Whether either name is set.
    pub fn is_set(&self) -> bool {
        self.get().is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_earlier_name_answers_while_the_name_is_unset() {
        let var = Var::new("NOW", "BEFORE");
        let before = || Some(OsString::from("before"));
        assert_eq!(var.pick(None, before), Some("before".into()));
        assert!(var.noted.load(Ordering::Relaxed));
        assert_eq!(var.pick(Some("now".into()), before), Some("now".into()));
        assert_eq!(var.pick(None, || None), None);
    }
}

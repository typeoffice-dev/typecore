//! What playing a metafile may take, whatever its records ask for.
//!
//! A record of a few bytes can name an object of megabytes, and a metafile
//! holds as many records as fit in it: played as written, its picture is
//! the product of the two. [`Work`] counts the bytes each record goes
//! through again (the object it names, the clip it combines or saves) and
//! those it writes into the document, and playing ends with an error once
//! nothing is left of them. What is left is shared with whoever started the
//! playing, who may play one metafile after another from it.

use alloc::rc::Rc;
use core::cell::Cell;

use crate::converter::PlayError;

/// The most bytes a metafile's records go through and write where nothing
/// else is stated. What an object holds is read once without being counted,
/// so this bounds what is drawn again, not how large a picture is.
const BYTES: usize = 256 << 20;

/// What an element of the document takes beside its text.
pub(super) const ELEMENT: usize = 256;

/// What is left to a metafile's records. A clone takes from the same.
#[derive(Clone, Debug)]
pub(super) struct Work {
    left: Rc<Cell<usize>>,
}

impl Default for Work {
    fn default() -> Self {
        Self::from(Rc::new(Cell::new(BYTES)))
    }
}

impl From<Rc<Cell<usize>>> for Work {
    fn from(left: Rc<Cell<usize>>) -> Self {
        Self { left }
    }
}

impl Work {
    /// Takes `bytes` from what is left; whether that much was.
    pub fn take(&self, bytes: usize) -> bool {
        let left = self.left.get().checked_sub(bytes);
        self.left.set(left.unwrap_or(0));

        left.is_some_and(|left| left > 0)
    }

    /// An error once more was asked for than there is.
    pub fn check(&self) -> Result<(), PlayError> {
        if self.left.get() == 0 {
            return Err(PlayError::invalid_record(
                "the records draw more bytes again than they may",
            ));
        }

        Ok(())
    }
}

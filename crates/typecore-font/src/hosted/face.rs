//! One face of the host's index.

use std::collections::BTreeSet;
use std::sync::Arc;

use crate::font_resolver::normalize_font_name;
use crate::font_set::slot_distance;
use crate::opentype::{FontError, FontFace};

/// One face of the host's index: the names it answers to, its style and where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostedFace {
    /// Every family name the face is registered under, as [`normalize_font_name`] spells it.
    pub(super) names: BTreeSet<String>,
    /// `OS/2.usWeightClass` of the face; decides the slot it fills.
    pub(super) weight: u16,
    pub(super) italic: bool,
    pub(super) file: String,
    pub(super) face_index: u32,
}

impl HostedFace {
    /// A face of the file `file` at `face_index` (0 for a file of one face) that answers to
    /// `families`, spelled however the host has them: each is put through
    /// [`normalize_font_name`] here. Its weight is 700 when `bold` and 400 otherwise
    /// ([`Self::with_weight`] states another).
    #[must_use]
    pub fn new<S: AsRef<str>>(
        families: impl IntoIterator<Item = S>,
        bold: bool,
        italic: bool,
        file: impl Into<String>,
        face_index: u32,
    ) -> Self {
        Self {
            names: families
                .into_iter()
                .map(|name| normalize_font_name(name.as_ref()))
                .filter(|name| !name.is_empty())
                .collect(),
            weight: if bold { 700 } else { 400 },
            italic,
            file: file.into(),
            face_index,
        }
    }

    /// The face with the weight its file states (`OS/2.usWeightClass`), which decides how
    /// near the regular and bold slots it sits among the faces of its family: a Light and a
    /// Regular face are both not bold, and the Regular one is the family's regular face.
    #[must_use]
    pub fn with_weight(mut self, weight: u16) -> Self {
        self.weight = weight;
        self
    }

    /// Every face of the file `bytes`, one entry each in file order, as the file itself
    /// states them: the names its faces register under, their weight and italic bit. The
    /// names and styles are the ones the app's own resolver reads from the same file, so a
    /// host never spells the normalization itself.
    ///
    /// # Errors
    ///
    /// [`FontError`] when a face does not parse.
    pub fn from_font_bytes(
        bytes: &Arc<Vec<u8>>,
        file: impl Into<String>,
    ) -> Result<Vec<Self>, FontError> {
        let file = file.into();
        let count = ttf_parser::fonts_in_collection(bytes).unwrap_or(1);
        (0..count)
            .map(|index| {
                let face = FontFace::from_shared(Arc::clone(bytes), index)?;
                let names = face.registered_names();
                Ok(
                    Self::new(names, false, face.face().is_italic(), file.clone(), index)
                        .with_weight(face.weight()),
                )
            })
            .collect()
    }

    /// The names the face answers to, as [`normalize_font_name`] spells them.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.names.iter().map(String::as_str)
    }

    /// Whether the face fills the bold slot of its families.
    #[must_use]
    pub fn bold(&self) -> bool {
        slot_distance(self.weight, false).0
    }

    /// Whether the face is italic.
    #[must_use]
    pub fn italic(&self) -> bool {
        self.italic
    }

    /// The face's weight.
    #[must_use]
    pub fn weight(&self) -> u16 {
        self.weight
    }

    /// The file that holds the face, as the host named it.
    #[must_use]
    pub fn file(&self) -> &str {
        &self.file
    }

    /// The face's place in its file when the file is a collection; 0 otherwise.
    #[must_use]
    pub fn face_index(&self) -> u32 {
        self.face_index
    }
}

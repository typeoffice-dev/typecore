//! The faces a page's glyph runs name: the display list's face table and,
//! index for index, the faces themselves, which a backend outlines glyphs
//! from.

use std::fmt;
use std::sync::Arc;

use slideglance_draw::{DisplayList, FaceId, FaceRef};
use slideglance_font::FontFace;

/// The faces a display list's glyph runs are drawn in, `faces[i]` drawing
/// the runs that name `FaceId` `i`.
#[derive(Clone, Default)]
pub struct Faces(Vec<Arc<FontFace>>);

impl Faces {
    /// Every face, in the order of the display list's face table.
    #[must_use]
    pub fn as_slice(&self) -> &[Arc<FontFace>] {
        &self.0
    }

    /// Every face, to add those of another drawing moved into this one
    /// ([`crate::merge::put_element`]).
    pub fn faces_mut(&mut self) -> &mut Vec<Arc<FontFace>> {
        &mut self.0
    }

    /// The id `face` is drawn by in `list`, adding it to both tables the
    /// first time; `None` past `u32::MAX` faces, which draws nothing.
    ///
    /// A face is named by its own family, its effective weight and whether
    /// it draws italic, never by the family a run asked for, so a face a
    /// fallback chain reached names itself. Two different faces naming
    /// themselves alike (a document's own copy of a family beside the app's)
    /// are told apart by a number after the family.
    pub(crate) fn id_of(&mut self, list: &mut DisplayList, face: &Arc<FontFace>) -> Option<FaceId> {
        let family = face.family_name().unwrap_or_default();
        let reference = |family: String| FaceRef {
            family,
            weight: face.effective_weight(),
            italic: face.draws_italic(),
        };
        let mut candidate = reference(family.clone());
        let mut copy = 1;
        loop {
            match list.faces().iter().position(|f| *f == candidate) {
                Some(index) if self.0.get(index).is_some_and(|f| f.same_face(face)) => {
                    return list.add_face(candidate);
                }
                Some(_) => {
                    copy += 1;
                    candidate = reference(format!("{family} #{copy}"));
                }
                None => {
                    let id = list.add_face(candidate)?;
                    self.0.push(Arc::clone(face));
                    return Some(id);
                }
            }
        }
    }
}

impl PartialEq for Faces {
    fn eq(&self, other: &Self) -> bool {
        self.0.len() == other.0.len() && self.0.iter().zip(&other.0).all(|(a, b)| a.same_face(b))
    }
}

impl fmt::Debug for Faces {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list()
            .entries(self.0.iter().map(|face| face.family_name()))
            .finish()
    }
}

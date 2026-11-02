// Font family names are mixed-case proper nouns rather than code identifiers.
#![allow(clippy::doc_markdown)]

//! Faces looked up when a walk reaches them, not when the list that holds them is made.
//!
//! A character the face chosen for its run lacks is looked for down a list of faces (the
//! run's other slots, the platform's linked faces, the deck's own, the faces the chain ends in,
//! the theme's script faces). The list used to be resolved whole before the walk began, so a
//! host that fetches a file when a lookup asks for it fetched every file of the list for one
//! missing bullet. The lists are now values naming their entries, and an entry is looked up
//! when the walk gets to it, in list order, so the walk asks for the files up to the first
//! face that carries the character and for none after it.
//!
//! **A file that has not arrived ends the walk** ([`Probe::Waiting`]). The character keeps the
//! face it has for now, the file is asked for, and the slide that asked lays out again once it
//! arrives ([`crate::FontReport::record_waiting`], the layout memo's `asked`), when the walk
//! continues from that entry. The files asked for are those the walk reached, never those
//! after the first gap.
//!
//! **An entry that cannot carry the character is passed without being read.** Each file of the
//! chain's end has a pinned table of the code points it may carry
//! ([`crate::AppFonts::may_carry`]); the table over-claims at most, so a skipped entry never
//! held the character.

use std::cell::RefCell;
use std::sync::Arc;

use crate::app_fonts::{AppFonts, AppLookup, WaitingFace};
use crate::font_report::FontReport;
use crate::hold;
use crate::opentype::FontFace;
use crate::text_measurer::FontStyle;

thread_local! {
    /// The first file each lookup under way asked for that had not arrived, innermost last.
    static WAITS: RefCell<Vec<Option<WaitingFace>>> = const { RefCell::new(Vec::new()) };
}

/// Notes that a lookup under way on this thread asked for `waiting`, which has not arrived.
pub(crate) fn note_wait(waiting: &WaitingFace) {
    WAITS.with(|waits| {
        if let Some(top) = waits.borrow_mut().last_mut() {
            top.get_or_insert_with(|| waiting.clone());
        }
    });
}

/// What one lookup of a face answered: the face, a file that has not arrived, or nothing.
#[derive(Debug, Clone)]
pub enum Probe {
    /// The face.
    Face(Arc<FontFace>),
    /// The face is in a file that has not arrived.
    Waiting(WaitingFace),
    /// No such face, or its file cannot be used.
    Absent,
}

impl Probe {
    /// `ask`'s answer, or the first file it asked for that had not arrived when it answered
    /// nothing: how a lookup through a resolver chain, which returns a face or none, says
    /// which of the two it meant.
    pub fn of(ask: impl FnOnce() -> Option<Arc<FontFace>>) -> Self {
        WAITS.with(|waits| waits.borrow_mut().push(None));
        let face = ask();
        let waiting = WAITS.with(|waits| waits.borrow_mut().pop()).flatten();
        match (face, waiting) {
            (Some(face), _) => Self::Face(face),
            (None, Some(waiting)) => Self::Waiting(waiting),
            (None, None) => Self::Absent,
        }
    }
}

/// The face a walk over a [`FaceList`] ended on, and the file it stopped at.
#[derive(Debug, Clone, Default)]
pub struct Picked {
    /// The face, when the walk found one it can answer with now.
    pub face: Option<Arc<FontFace>>,
    /// The file that has not arrived and ended the walk.
    pub waiting: Option<WaitingFace>,
}

#[derive(Clone)]
enum Entry {
    Ready(Arc<FontFace>),
    App {
        app: Arc<AppFonts>,
        family: &'static str,
    },
}

/// An ordered list of faces, each looked up when asked for: the faces a chain ends in.
///
/// [`AppFonts::last_resort_list`] makes the list of the app set; [`Self::ready`] holds faces
/// already read. A walk asks [`Self::probe`] for entry after entry; nothing is read ahead.
#[derive(Clone)]
pub struct FaceList {
    entries: Arc<[Entry]>,
    /// Where the faces come from when no entry gives a face at all: the faces installed on
    /// the machine and supplied by the host ([`AppFonts::rescue_faces`]).
    rescue: Option<Arc<AppFonts>>,
    report: Option<Arc<FontReport>>,
}

impl FaceList {
    /// A list of faces already read.
    #[must_use]
    pub fn ready(faces: Vec<Arc<FontFace>>) -> Self {
        Self {
            entries: faces.into_iter().map(Entry::Ready).collect(),
            rescue: None,
            report: None,
        }
    }

    /// The regular faces of `families` in `app`, each read when asked for. Where `app` reads
    /// none of them, the list is the faces installed or supplied in their place
    /// ([`AppFonts::rescue_faces`]).
    #[must_use]
    pub fn of_app(app: &Arc<AppFonts>, families: &'static [&'static str]) -> Self {
        Self {
            entries: families
                .iter()
                .map(|family| Entry::App {
                    app: Arc::clone(app),
                    family,
                })
                .collect(),
            rescue: app.has_rescue().then(|| Arc::clone(app)),
            report: None,
        }
    }

    /// The list recording into `report` each file it asks for that has not arrived.
    #[must_use]
    pub fn with_report(mut self, report: &Arc<FontReport>) -> Self {
        self.report = Some(Arc::clone(report));
        self
    }

    /// How many entries the list has.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the list has no entry and nothing to rescue it with.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty() && self.rescue.is_none()
    }

    /// Entry `index`, looked up now. A run held for a hosted file asks for no file
    /// ([`crate::hold`]): an entry whose file has not arrived answers nothing then.
    #[must_use]
    pub fn probe(&self, index: usize) -> Probe {
        match self.entries.get(index) {
            None => Probe::Absent,
            Some(Entry::Ready(face)) => Probe::Face(Arc::clone(face)),
            Some(Entry::App { app, family }) => {
                if hold::run_is_held() {
                    return app
                        .held_face(family, FontStyle::default())
                        .map_or(Probe::Absent, Probe::Face);
                }
                match app.lookup(family, FontStyle::default()) {
                    AppLookup::Face(face) => Probe::Face(face),
                    AppLookup::Waiting(waiting) => {
                        if let Some(report) = &self.report {
                            report.record_waiting(waiting.clone());
                        }
                        Probe::Waiting(waiting)
                    }
                    AppLookup::Absent => Probe::Absent,
                }
            }
        }
    }

    /// Whether entry `index` may carry `ch`: false only when the entry is known to lack it
    /// without reading it.
    #[must_use]
    pub fn may_carry(&self, index: usize, ch: char) -> bool {
        match self.entries.get(index) {
            Some(Entry::App { app, family }) => app.may_carry(family, ch),
            Some(Entry::Ready(_)) | None => true,
        }
    }

    /// The file entry `index` waits for when it has not arrived, asking for nothing.
    #[must_use]
    pub fn waiting_of(&self, family: &str) -> Option<WaitingFace> {
        self.entries.iter().find_map(|entry| match entry {
            Entry::App { app, family: f } if f.eq_ignore_ascii_case(family) => {
                app.waiting_of(f, FontStyle::default())
            }
            _ => None,
        })
    }

    /// The faces standing in for the list when no entry gives one: those installed on the
    /// machine and supplied by the host.
    #[must_use]
    pub fn rescue(&self) -> Vec<Arc<FontFace>> {
        self.rescue
            .as_ref()
            .map_or_else(Vec::new, |app| app.rescue_faces())
    }

    /// Whether some entry gives a face now, every entry asked in order up to the first that
    /// does. A file that has not arrived ends the question: a face will come.
    fn gives_a_face(&self) -> Option<Probe> {
        (0..self.entries.len())
            .map(|index| self.probe(index))
            .find(|probe| !matches!(probe, Probe::Absent))
    }

    /// The first face of the list, entries asked in order.
    #[must_use]
    pub fn first(&self) -> Picked {
        match self.gives_a_face() {
            Some(Probe::Face(face)) => Picked {
                face: Some(face),
                waiting: None,
            },
            Some(Probe::Waiting(waiting)) => Picked {
                face: None,
                waiting: Some(waiting),
            },
            Some(Probe::Absent) | None => Picked {
                face: self.rescue().into_iter().next(),
                waiting: None,
            },
        }
    }

    /// Every face of the list, every entry asked: the list as it was read whole. For callers
    /// that want all of it; a walk uses [`Self::probe`].
    #[must_use]
    pub fn resolved(&self) -> Vec<Arc<FontFace>> {
        let own: Vec<Arc<FontFace>> = (0..self.entries.len())
            .filter_map(|index| match self.probe(index) {
                Probe::Face(face) => Some(face),
                Probe::Waiting(_) | Probe::Absent => None,
            })
            .collect();
        if own.is_empty() { self.rescue() } else { own }
    }

    /// The face of the list that draws `text`: the first one with a glyph for every character
    /// of `text` that any face of the list has a glyph for, or the first face of the list when
    /// none qualifies ([`crate::last_resort::face_for_text`] states the rule).
    ///
    /// The first face that carries every character answers, and no entry after it is asked
    /// for: when some face carries all of them, every character is carried, so no earlier
    /// face qualified. Only when none does is every entry that may carry a character of the
    /// text asked, to tell the characters nobody carries from the rest. A file that has not
    /// arrived ends the walk and is named in [`Picked::waiting`], with the first face as the
    /// answer for now.
    #[must_use]
    pub fn face_for_text(&self, text: &str) -> Picked {
        let mut chars: Vec<char> = text.chars().collect();
        chars.sort_unstable();
        chars.dedup();
        let mut read: Vec<(usize, Arc<FontFace>)> = Vec::new();
        for index in 0..self.entries.len() {
            if !chars.iter().all(|&ch| self.may_carry(index, ch)) {
                continue;
            }
            match self.probe(index) {
                Probe::Face(face) => {
                    if chars.iter().all(|&ch| face.glyph_index(ch).is_some()) {
                        return Picked {
                            face: Some(face),
                            waiting: None,
                        };
                    }
                    read.push((index, face));
                }
                Probe::Waiting(waiting) => return self.provisional(waiting),
                Probe::Absent => {}
            }
        }
        // No face carries the whole text: every entry that may carry some of it is read.
        for index in 0..self.entries.len() {
            if read.iter().any(|(held, _)| *held == index)
                || !chars.iter().any(|&ch| self.may_carry(index, ch))
            {
                continue;
            }
            match self.probe(index) {
                Probe::Face(face) => read.push((index, face)),
                Probe::Waiting(waiting) => return self.provisional(waiting),
                Probe::Absent => {}
            }
        }
        read.sort_by_key(|(index, _)| *index);
        let faces: Vec<Arc<FontFace>> = read.into_iter().map(|(_, face)| face).collect();
        if faces.is_empty() {
            // Nothing the entries may carry is read: the list stands in its rescue, or in its
            // first face.
            let rescue = self.rescue();
            if !rescue.is_empty() && self.gives_a_face().is_none() {
                return Picked {
                    face: crate::last_resort::face_for_text(&rescue, text).cloned(),
                    waiting: None,
                };
            }
            return self.first();
        }
        // A character no face carries is ignored in the decision; when no character is
        // carried by any face, the list's first face answers, which an entry the table passed
        // without reading may be.
        if chars
            .iter()
            .all(|&ch| faces.iter().all(|face| face.glyph_index(ch).is_none()))
        {
            return self.first();
        }
        let chosen = faces.iter().find(|face| {
            chars.iter().all(|&ch| {
                face.glyph_index(ch).is_some()
                    || faces.iter().all(|other| other.glyph_index(ch).is_none())
            })
        });
        match chosen {
            Some(face) => Picked {
                face: Some(Arc::clone(face)),
                waiting: None,
            },
            None => self.first(),
        }
    }

    /// The answer for now when the walk ended at `waiting`: the first face the list gives
    /// without asking for it.
    fn provisional(&self, waiting: WaitingFace) -> Picked {
        let face = (0..self.entries.len()).find_map(|index| match &self.entries[index] {
            Entry::Ready(face) => Some(Arc::clone(face)),
            Entry::App { app, family } => app.held_face(family, FontStyle::default()),
        });
        Picked {
            face,
            waiting: Some(waiting),
        }
    }
}

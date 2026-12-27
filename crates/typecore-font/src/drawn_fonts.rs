// Font family names are mixed-case proper nouns rather than code identifiers.
#![allow(clippy::doc_markdown)]

//! What a drawing's text was drawn in, per drawing and for the document: the families drawn in
//! a face other than the one the document names, and the app-set groups the text waits for. In a
//! presentation a drawing is a slide, and the lists name slides by their index.
//!
//! A drawing records its answers on the thread that makes it ([`DrawingFonts::recording`]),
//! whatever chain and report it draws through: two drawings made at once through one chain
//! keep apart, and a drawing's answer is made again only when it is drawn again. The
//! document's answer ([`DocumentFontUse::of`]) gathers the drawings' answers without asking
//! anything of the faces, so one edit changes it by the one drawing it redrew.

use std::cell::RefCell;

use crate::app_fonts::{AppFontGroup, WaitingFace};
use crate::font_report::{FontStep, FontSubstitution, InstalledRecord};

thread_local! {
    /// The drawings under way on this thread, innermost last.
    static DRAWINGS: RefCell<Vec<Recording>> = const { RefCell::new(Vec::new()) };
}

/// One drawing under way.
#[derive(Default)]
struct Recording {
    fonts: DrawingFonts,
    /// The first file the candidate lookup under way asked for that had not arrived.
    walking: Option<WaitingFace>,
    /// How many candidate lookups are under way ([`Walk`]).
    walks: usize,
}

/// Keeps `row`, a family a face of another family answered, in the drawing under way.
pub(crate) fn note_row(row: &FontSubstitution) {
    if !row.step.is_substitution() {
        return;
    }
    DRAWINGS.with(|d| {
        if let Some(top) = d.borrow_mut().last_mut()
            && !top.fonts.substituted.contains(row)
        {
            top.fonts.substituted.push(row.clone());
        }
    });
}

/// Keeps `family`, one of a run's own families that a face of that family answered, in the
/// drawing under way, unless the face was one installed on the machine, which
/// [`note_installed`] keeps.
pub(crate) fn note_own(family: &str) {
    DRAWINGS.with(|d| {
        if let Some(top) = d.borrow_mut().last_mut()
            && !top.fonts.own.iter().any(|held| held == family)
            && !(top.fonts.installed.used.iter()).any(|row| row.requested == family)
        {
            top.fonts.own.push(family.to_owned());
        }
    });
}

/// Gives the drawing under way on this thread `normalized`, a family name looked up among the
/// deck's own faces, answered or not.
pub(crate) fn note_named(normalized: &str) {
    DRAWINGS.with(|d| {
        if let Some(top) = d.borrow_mut().last_mut()
            && !top.fonts.installed.named.contains(normalized)
        {
            top.fonts.installed.named.insert(normalized.to_owned());
        }
    });
}

/// Gives the drawing under way an app-set file asked for that has not arrived. Only a
/// lookup of one of a run's own candidates counts ([`Walk`]): the first file it waits for is
/// the face the run would be drawn in, and the files it asks after it are asked only because
/// that one is missing. A fallback list a measurer gathers ahead of need asks for faces a run
/// draws with only where the faces before them lack a character, and is not a wait.
pub(crate) fn note_waiting(waiting: &WaitingFace) {
    DRAWINGS.with(|d| {
        if let Some(top) = d.borrow_mut().last_mut()
            && top.walks > 0
        {
            top.walking.get_or_insert_with(|| waiting.clone());
        }
    });
}

/// Gives the drawing under way on this thread `row`, a family a face installed on the machine
/// answered.
pub(crate) fn note_installed(row: &FontSubstitution) {
    DRAWINGS.with(|d| {
        if let Some(top) = d.borrow_mut().last_mut()
            && !top.fonts.installed.used.contains(row)
        {
            top.fonts.installed.used.push(row.clone());
        }
    });
}

/// Gives the drawing under way on this thread `normalized`, a family name looked up among
/// the faces installed on the machine, answered or not.
pub(crate) fn note_installed_ask(normalized: &str) {
    DRAWINGS.with(|d| {
        if let Some(top) = d.borrow_mut().last_mut()
            && !top.fonts.installed.asked.contains(normalized)
        {
            top.fonts.installed.asked.insert(normalized.to_owned());
        }
    });
}

/// The lookup of one of a run's candidates, under way until dropped
/// ([`crate::LastResortResolver`] opens one for each candidate and theme font it asks).
pub struct Walk {
    /// The drawing it counts in, by its place among the drawings under way.
    at: Option<usize>,
}

impl Walk {
    /// Starts a candidate lookup in the drawing under way on this thread, if any.
    #[must_use]
    pub fn start() -> Self {
        let at = DRAWINGS.with(|d| {
            let mut d = d.borrow_mut();
            let at = d.len().checked_sub(1)?;
            d[at].walks += 1;
            Some(at)
        });
        Self { at }
    }
}

impl Drop for Walk {
    fn drop(&mut self) {
        let Some(at) = self.at else { return };
        DRAWINGS.with(|d| {
            let mut d = d.borrow_mut();
            let Some(top) = d.get_mut(at) else { return };
            top.walks = top.walks.saturating_sub(1);
            if top.walks == 0
                && let Some(waiting) = top.walking.take()
                && !top.fonts.waiting.contains(&waiting)
            {
                top.fonts.waiting.push(waiting);
            }
        });
    }
}

/// Ends the innermost drawing under way, handing what it recorded to the drawing around it
/// too, when one is: the drawing of a picture inside a slide is part of the slide's.
struct Pop {
    finished: bool,
}

impl Pop {
    fn finish(mut self) -> DrawingFonts {
        self.finished = true;
        DRAWINGS.with(|d| {
            let mut d = d.borrow_mut();
            let fonts = d.pop().map(|r| r.fonts).unwrap_or_default();
            if let Some(outer) = d.last_mut() {
                outer.fonts.take_in(&fonts);
            }
            fonts
        })
    }
}

/// Gives the drawing under way on this thread what `fonts` records, as a drawing inside it
/// hands it over when it ends: what a measurement answered from memory recorded when it was
/// made.
pub(crate) fn replay(fonts: &DrawingFonts) {
    DRAWINGS.with(|d| {
        if let Some(top) = d.borrow_mut().last_mut() {
            top.fonts.take_in(fonts);
        }
    });
}

impl Drop for Pop {
    /// A drawing that unwound still leaves the list as it found it.
    fn drop(&mut self) {
        if !self.finished {
            DRAWINGS.with(|d| {
                d.borrow_mut().pop();
            });
        }
    }
}

/// What one drawing's text was drawn in.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DrawingFonts {
    /// The families its text named that a face of another family answered, each with the
    /// step that answered and the face used, once each in the order first asked.
    pub substituted: Vec<FontSubstitution>,
    /// The families its text named that a face of the family itself answered, from the deck
    /// or the app set, once each in the order first asked. A family a face installed on the
    /// machine answered is in [`InstalledRecord::used`] instead.
    pub own: Vec<String>,
    /// The app-set files its text asked for that have not arrived, once each in the order
    /// first asked: the slide waits for their groups and is not drawn in another face.
    pub waiting: Vec<WaitingFace>,
    /// What its text asked of the faces installed on the machine and which of them drew it:
    /// the slide is drawn again when an installed font change touches one of the names it
    /// asked ([`InstalledRecord::touches`]).
    pub installed: InstalledRecord,
}

impl DrawingFonts {
    /// `draw` run as one drawing, with what its text was drawn in: every family a face of
    /// another family answered and every file it waits for, through whatever chain it draws
    /// on this thread, in the order first asked.
    pub fn recording<R>(draw: impl FnOnce() -> R) -> (R, Self) {
        DRAWINGS.with(|d| d.borrow_mut().push(Recording::default()));
        let pop = Pop { finished: false };
        let out = draw();
        (out, pop.finish())
    }

    /// Adds what `other` records that this does not hold yet, each list in its order.
    fn take_in(&mut self, other: &DrawingFonts) {
        for row in &other.substituted {
            if !self.substituted.contains(row) {
                self.substituted.push(row.clone());
            }
        }
        for family in &other.own {
            if !self.own.contains(family) {
                self.own.push(family.clone());
            }
        }
        for w in &other.waiting {
            if !self.waiting.contains(w) {
                self.waiting.push(w.clone());
            }
        }
        self.installed.extend(&other.installed);
    }

    /// Records in the drawing under way on this thread what this records, as a drawing
    /// inside it hands it over when it ends: what a measurement a memo answers recorded when
    /// it was made.
    pub fn record_again(&self) {
        replay(self);
    }

    /// Whether the drawing recorded nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.substituted.is_empty()
            && self.own.is_empty()
            && self.waiting.is_empty()
            && self.installed.used.is_empty()
            && self.installed.asked.is_empty()
            && self.installed.named.is_empty()
    }

    /// Whether the slide waits for a group: its text asked for a face whose file has not
    /// arrived.
    #[must_use]
    pub fn waits(&self) -> bool {
        !self.waiting.is_empty()
    }

    /// The groups the slide waits for, once each, in the order first asked.
    #[must_use]
    pub fn groups(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        for w in &self.waiting {
            if !out.contains(&w.group.as_str()) {
                out.push(&w.group);
            }
        }
        out
    }
}

/// A family the deck's text named that another face drew, and the slides it was drawn on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubstitutedFamily {
    /// The family the deck named.
    pub requested: String,
    /// The step that answered.
    pub step: FontStep,
    /// The family drawn instead; `None` where nothing answered.
    pub used: Option<String>,
    /// The pages it was drawn on, by index from 0, ascending.
    pub pages: Vec<usize>,
}

/// A group of the app set the deck's text waits for, and the slides that wait for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaitingGroup {
    /// The group's identifier ([`AppFontGroup::id`]).
    pub group: String,
    /// The group's size in bytes: what fetching it takes.
    pub bytes: u64,
    /// The pages that wait for it, by index from 0, ascending.
    pub pages: Vec<usize>,
}

/// A family the deck's text named that a face installed on the machine drew, and the slides
/// it was drawn on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledFamily {
    /// The family the deck named.
    pub requested: String,
    /// The family of the installed face that drew it.
    pub used: String,
    /// The pages it was drawn on, by index from 0, ascending.
    pub pages: Vec<usize>,
}

/// A family the deck's text named that a face of the family itself drew, from the deck or the
/// app set, and the slides it was drawn on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnFamily {
    /// The family the deck named.
    pub family: String,
    /// The pages it was drawn on, by index from 0, ascending.
    pub pages: Vec<usize>,
}

/// What a deck's slides were drawn in: the families drawn in another face, the families drawn
/// in a face installed on the machine and the groups the slides wait for, each with its slides.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DocumentFontUse {
    /// One row per family and the face that drew it, ordered by family, then by the face.
    pub substituted: Vec<SubstitutedFamily>,
    /// One row per group, in the order the lock lists the groups.
    pub waiting: Vec<WaitingGroup>,
    /// One row per family and the installed face that drew it, ordered by family, then by
    /// the face.
    pub installed: Vec<InstalledFamily>,
    /// One row per family a face of the family itself drew, ordered by family.
    pub own: Vec<OwnFamily>,
}

impl DocumentFontUse {
    /// The deck's answer from its slides' answers, each by its slide's index; `groups` are
    /// the set's groups ([`crate::app_font_groups`]), which give the order and the sizes.
    #[must_use]
    pub fn of<'s>(
        slides: impl IntoIterator<Item = (usize, &'s DrawingFonts)>,
        groups: &[AppFontGroup],
    ) -> Self {
        let mut substituted: Vec<SubstitutedFamily> = Vec::new();
        let mut installed: Vec<InstalledFamily> = Vec::new();
        let mut own: Vec<OwnFamily> = Vec::new();
        let mut waiting: Vec<WaitingGroup> = groups
            .iter()
            .map(|g| WaitingGroup {
                group: g.id.clone(),
                bytes: g.bytes,
                pages: Vec::new(),
            })
            .collect();
        for (index, fonts) in slides {
            for row in &fonts.substituted {
                let at = substituted.iter().position(|s| {
                    s.requested == row.requested && s.step == row.step && s.used == row.used
                });
                let family = match at {
                    Some(at) => &mut substituted[at],
                    None => {
                        substituted.push(SubstitutedFamily {
                            requested: row.requested.clone(),
                            step: row.step,
                            used: row.used.clone(),
                            pages: Vec::new(),
                        });
                        let last = substituted.len() - 1;
                        &mut substituted[last]
                    }
                };
                family.pages.push(index);
            }
            for family in &fonts.own {
                match own.iter_mut().find(|f| f.family == *family) {
                    Some(row) => row.pages.push(index),
                    None => own.push(OwnFamily {
                        family: family.clone(),
                        pages: vec![index],
                    }),
                }
            }
            for row in &fonts.installed.used {
                let Some(used) = &row.used else { continue };
                match installed
                    .iter_mut()
                    .find(|f| f.requested == row.requested && f.used == *used)
                {
                    Some(family) => family.pages.push(index),
                    None => installed.push(InstalledFamily {
                        requested: row.requested.clone(),
                        used: used.clone(),
                        pages: vec![index],
                    }),
                }
            }
            for group in fonts.groups() {
                if let Some(row) = waiting.iter_mut().find(|w| w.group == group) {
                    row.pages.push(index);
                }
            }
        }
        for family in &mut substituted {
            family.pages.sort_unstable();
            family.pages.dedup();
        }
        substituted
            .sort_by(|a, b| (&a.requested, &a.used, a.step).cmp(&(&b.requested, &b.used, b.step)));
        waiting.retain_mut(|w| {
            w.pages.sort_unstable();
            w.pages.dedup();
            !w.pages.is_empty()
        });
        for family in &mut installed {
            family.pages.sort_unstable();
            family.pages.dedup();
        }
        installed.sort_by(|a, b| (&a.requested, &a.used).cmp(&(&b.requested, &b.used)));
        for row in &mut own {
            row.pages.sort_unstable();
            row.pages.dedup();
        }
        own.sort_by(|a, b| a.family.cmp(&b.family));
        Self {
            substituted,
            waiting,
            installed,
            own,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use std::sync::Arc;
    use std::thread;

    use crate::font_report::FontReport;

    fn row(requested: &str, step: FontStep, used: &str) -> FontSubstitution {
        FontSubstitution {
            requested: requested.into(),
            step,
            used: Some(used.into()),
            file: None,
        }
    }

    fn waiting(file: &str, group: &str) -> WaitingFace {
        WaitingFace {
            file: file.into(),
            group: group.into(),
        }
    }

    fn group(id: &str, bytes: u64) -> AppFontGroup {
        AppFontGroup {
            id: id.into(),
            essential: false,
            bytes,
            files: Vec::new(),
        }
    }

    #[test]
    fn a_drawing_keeps_only_what_it_asked_and_leaves_the_named_faces_out() {
        let report = FontReport::new();
        let ((), first) = DrawingFonts::recording(|| {
            report.record("Calibri", FontStep::Mapped, Some("Carlito"));
            report.record("Carlito", FontStep::Supplied, Some("Carlito"));
            // Outside a candidate lookup: a fallback list gathered ahead of need.
            report.record_waiting(waiting("NotoSansCJKtc-Regular.otf", "sans-tc"));
            let _walk = Walk::start();
            report.record_waiting(waiting("NotoSansCJKjp-Regular.otf", "sans-jp"));
            report.record_waiting(waiting("NotoSansCJKsc-Regular.otf", "sans-sc"));
        });
        assert_eq!(
            first.substituted,
            vec![row("Calibri", FontStep::Mapped, "Carlito")]
        );
        assert_eq!(first.groups(), vec!["sans-jp"]);
        // The same report, a second drawing: the rows it already holds are this drawing's too.
        let ((), second) = DrawingFonts::recording(|| {
            report.record("Calibri", FontStep::Mapped, Some("Carlito"));
        });
        assert_eq!(
            second.substituted,
            vec![row("Calibri", FontStep::Mapped, "Carlito")]
        );
        assert!(!second.waits(), "the first drawing's wait stays with it");
        assert_eq!(report.take_asked().len(), 3);
    }

    #[test]
    fn a_drawing_inside_another_is_part_of_it_and_drawings_on_two_threads_keep_apart() {
        let report = FontReport::new();
        let ((inner, ()), outer) = DrawingFonts::recording(|| {
            let inner = DrawingFonts::recording(|| {
                report.record("Cambria", FontStep::Mapped, Some("Caladea"));
            });
            report.record("Calibri", FontStep::Mapped, Some("Carlito"));
            (inner.1, ())
        });
        assert_eq!(inner.substituted.len(), 1);
        assert_eq!(outer.substituted.len(), 2);
        let report = Arc::new(report);
        let other = Arc::clone(&report);
        let ((), here) = DrawingFonts::recording(|| {
            let there = thread::spawn(move || {
                DrawingFonts::recording(|| other.record("Arial", FontStep::Mapped, None)).1
            })
            .join()
            .expect("the thread draws");
            assert_eq!(there.substituted.len(), 1);
        });
        assert!(here.substituted.is_empty(), "{here:?}");
    }

    #[test]
    fn the_deck_lists_each_family_and_group_with_its_slides_in_a_fixed_order() {
        let a = DrawingFonts {
            substituted: vec![
                row("Yu Gothic", FontStep::CjkFallback, "Noto Sans CJK KR"),
                row("Calibri", FontStep::Mapped, "Carlito"),
            ],
            waiting: vec![
                waiting("NotoSerifCJKjp-Regular.otf", "serif-jp"),
                waiting("NotoSansCJKjp-Regular.otf", "sans-jp"),
                waiting("NotoSansCJKjp-Bold.otf", "sans-jp"),
            ],
            own: vec!["Pretendard".into(), "Inter".into()],
            installed: InstalledRecord::default(),
        };
        let b = DrawingFonts {
            substituted: vec![row("Calibri", FontStep::Mapped, "Carlito")],
            waiting: vec![waiting("NotoSansCJKjp-Regular.otf", "sans-jp")],
            own: vec!["Pretendard".into()],
            installed: InstalledRecord::default(),
        };
        let groups = [group("base", 1), group("sans-jp", 2), group("serif-jp", 3)];
        let deck = DocumentFontUse::of([(8, &b), (3, &a), (8, &b)], &groups);
        assert_eq!(
            deck.substituted,
            vec![
                SubstitutedFamily {
                    requested: "Calibri".into(),
                    step: FontStep::Mapped,
                    used: Some("Carlito".into()),
                    pages: vec![3, 8],
                },
                SubstitutedFamily {
                    requested: "Yu Gothic".into(),
                    step: FontStep::CjkFallback,
                    used: Some("Noto Sans CJK KR".into()),
                    pages: vec![3],
                },
            ]
        );
        assert_eq!(
            deck.waiting,
            vec![
                WaitingGroup {
                    group: "sans-jp".into(),
                    bytes: 2,
                    pages: vec![3, 8],
                },
                WaitingGroup {
                    group: "serif-jp".into(),
                    bytes: 3,
                    pages: vec![3],
                },
            ]
        );
        assert_eq!(
            deck.own,
            vec![
                OwnFamily {
                    family: "Inter".into(),
                    pages: vec![3],
                },
                OwnFamily {
                    family: "Pretendard".into(),
                    pages: vec![3, 8],
                },
            ]
        );
    }

    /// A drawing keeps what its text asked of the installed faces and which of them drew it,
    /// a picture drawn inside it included, and the deck lists each installed family with its
    /// slides apart from the families drawn in another face.
    #[test]
    fn a_drawing_keeps_its_installed_answers_and_the_deck_lists_them_with_their_slides() {
        let report = FontReport::new();
        let ((), first) = DrawingFonts::recording(|| {
            report.note_installed_ask("pretendard");
            report.record_installed("Pretendard", "Pretendard", [7; 32]);
            let ((), inner) = DrawingFonts::recording(|| {
                report.note_installed_ask("montserrat");
                report.record_installed("Montserrat", "Montserrat", [9; 32]);
            });
            assert_eq!(inner.installed.used.len(), 1);
        });
        assert_eq!(first.installed.used.len(), 2, "{first:?}");
        assert!(first.substituted.is_empty(), "{first:?}");
        assert!(
            first
                .installed
                .touches(&BTreeSet::from(["montserrat".to_owned()]))
        );
        let ((), second) = DrawingFonts::recording(|| {
            report.record_installed("Pretendard", "Pretendard", [7; 32]);
        });
        let deck = DocumentFontUse::of([(4, &second), (0, &first)], &[]);
        assert_eq!(
            deck.installed,
            vec![
                InstalledFamily {
                    requested: "Montserrat".into(),
                    used: "Montserrat".into(),
                    pages: vec![0],
                },
                InstalledFamily {
                    requested: "Pretendard".into(),
                    used: "Pretendard".into(),
                    pages: vec![0, 4],
                },
            ]
        );
        assert!(deck.substituted.is_empty());
    }
}

// Font family names are mixed-case proper nouns rather than code identifiers.
#![allow(clippy::doc_markdown)]

//! What a slide's text was drawn in, per slide and for the deck: the families drawn in a face
//! other than the one the deck names, and the app-set groups the text waits for.
//!
//! One drawing records its answers in a [`FontReport`] of its own ([`SlideFonts::take`]), so
//! a slide's answer is that slide's alone and is made again only when the slide is drawn
//! again. The deck's answer ([`DeckFontUse::of`]) gathers the slides' answers without asking
//! anything of the faces, so one edit changes it by the one slide it redrew.

use crate::app_fonts::{AppFontGroup, WaitingFace};
use crate::font_report::{FontReport, FontStep, FontSubstitution};

/// What one slide's text was drawn in.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SlideFonts {
    /// The families its text named that a face of another family answered, each with the
    /// step that answered and the face used, once each in the order first asked.
    pub substituted: Vec<FontSubstitution>,
    /// The app-set files its text asked for that have not arrived, once each in the order
    /// first asked: the slide waits for their groups and is not drawn in another face.
    pub waiting: Vec<WaitingFace>,
}

impl SlideFonts {
    /// What `report` recorded since it was last read, emptying it: the answers of the
    /// drawing made since.
    #[must_use]
    pub fn take(report: &FontReport) -> Self {
        let mut substituted: Vec<FontSubstitution> = Vec::new();
        for row in report.take_rows() {
            if row.step.is_substitution() && !substituted.contains(&row) {
                substituted.push(row);
            }
        }
        Self {
            substituted,
            waiting: report.take_waiting(),
        }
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
    /// The slides it was drawn on, by index from 0, ascending.
    pub slides: Vec<usize>,
}

/// A group of the app set the deck's text waits for, and the slides that wait for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaitingGroup {
    /// The group's identifier ([`AppFontGroup::id`]).
    pub group: String,
    /// The group's size in bytes: what fetching it takes.
    pub bytes: u64,
    /// The slides that wait for it, by index from 0, ascending.
    pub slides: Vec<usize>,
}

/// What a deck's slides were drawn in: the families drawn in another face and the groups the
/// slides wait for, each with its slides.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeckFontUse {
    /// One row per family and the face that drew it, ordered by family, then by the face.
    pub substituted: Vec<SubstitutedFamily>,
    /// One row per group, in the order the lock lists the groups.
    pub waiting: Vec<WaitingGroup>,
}

impl DeckFontUse {
    /// The deck's answer from its slides' answers, each by its slide's index; `groups` are
    /// the set's groups ([`crate::app_font_groups`]), which give the order and the sizes.
    #[must_use]
    pub fn of<'s>(
        slides: impl IntoIterator<Item = (usize, &'s SlideFonts)>,
        groups: &[AppFontGroup],
    ) -> Self {
        let mut substituted: Vec<SubstitutedFamily> = Vec::new();
        let mut waiting: Vec<WaitingGroup> = groups
            .iter()
            .map(|g| WaitingGroup {
                group: g.id.clone(),
                bytes: g.bytes,
                slides: Vec::new(),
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
                            slides: Vec::new(),
                        });
                        let last = substituted.len() - 1;
                        &mut substituted[last]
                    }
                };
                family.slides.push(index);
            }
            for group in fonts.groups() {
                if let Some(row) = waiting.iter_mut().find(|w| w.group == group) {
                    row.slides.push(index);
                }
            }
        }
        for family in &mut substituted {
            family.slides.sort_unstable();
            family.slides.dedup();
        }
        substituted
            .sort_by(|a, b| (&a.requested, &a.used, a.step).cmp(&(&b.requested, &b.used, b.step)));
        waiting.retain_mut(|w| {
            w.slides.sort_unstable();
            w.slides.dedup();
            !w.slides.is_empty()
        });
        Self {
            substituted,
            waiting,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn a_slide_takes_only_its_own_drawing_and_leaves_the_named_faces_out() {
        let report = FontReport::new();
        report.record("Calibri", FontStep::Mapped, Some("Carlito"));
        report.record("Carlito", FontStep::Supplied, Some("Carlito"));
        {
            let _walk = report.walk();
            report.record_waiting(waiting("NotoSansCJKjp-Regular.otf", "sans-jp"));
        }
        let first = SlideFonts::take(&report);
        assert_eq!(
            first.substituted,
            vec![row("Calibri", FontStep::Mapped, "Carlito")]
        );
        assert_eq!(first.groups(), vec!["sans-jp"]);
        report.record("Cambria", FontStep::Mapped, Some("Caladea"));
        let second = SlideFonts::take(&report);
        assert_eq!(
            second.substituted,
            vec![row("Cambria", FontStep::Mapped, "Caladea")]
        );
        assert!(
            !second.waits(),
            "the first drawing's wait was taken with it"
        );
    }

    #[test]
    fn the_deck_lists_each_family_and_group_with_its_slides_in_a_fixed_order() {
        let a = SlideFonts {
            substituted: vec![
                row("Yu Gothic", FontStep::CjkFallback, "Noto Sans CJK KR"),
                row("Calibri", FontStep::Mapped, "Carlito"),
            ],
            waiting: vec![
                waiting("NotoSerifCJKjp-Regular.otf", "serif-jp"),
                waiting("NotoSansCJKjp-Regular.otf", "sans-jp"),
                waiting("NotoSansCJKjp-Bold.otf", "sans-jp"),
            ],
        };
        let b = SlideFonts {
            substituted: vec![row("Calibri", FontStep::Mapped, "Carlito")],
            waiting: vec![waiting("NotoSansCJKjp-Regular.otf", "sans-jp")],
        };
        let groups = [group("base", 1), group("sans-jp", 2), group("serif-jp", 3)];
        let deck = DeckFontUse::of([(8, &b), (3, &a), (8, &b)], &groups);
        assert_eq!(
            deck.substituted,
            vec![
                SubstitutedFamily {
                    requested: "Calibri".into(),
                    step: FontStep::Mapped,
                    used: Some("Carlito".into()),
                    slides: vec![3, 8],
                },
                SubstitutedFamily {
                    requested: "Yu Gothic".into(),
                    step: FontStep::CjkFallback,
                    used: Some("Noto Sans CJK KR".into()),
                    slides: vec![3],
                },
            ]
        );
        assert_eq!(
            deck.waiting,
            vec![
                WaitingGroup {
                    group: "sans-jp".into(),
                    bytes: 2,
                    slides: vec![3, 8],
                },
                WaitingGroup {
                    group: "serif-jp".into(),
                    bytes: 3,
                    slides: vec![3],
                },
            ]
        );
    }
}

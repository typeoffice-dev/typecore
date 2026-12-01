// Font family names are mixed-case proper nouns rather than code
// identifiers, same rationale as `mapping.rs`.
#![allow(clippy::doc_markdown)]

//! Which step of the fallback chain answered, per render.
//!
//! A render that drew every run in the face the deck named and a render
//! that replaced half of them look identical from the outside: both
//! return an SVG and a PNG. This module is what tells them apart. Every
//! resolver that can substitute records what it did here, and the caller
//! reads [`FontReport::substitutions`] afterwards to name the families
//! that were replaced and what replaced them.
//!
//! One row per family the chain was asked for. A family asked for on
//! twenty slides is one row, because the answer is the same every time;
//! [`FontReport::substitution_events`] counts the asks instead, so a
//! caller that wants per-slide granularity reads it before and after
//! each slide.

use std::collections::BTreeSet;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use crate::app_fonts::WaitingFace;
use crate::drawn_fonts;

/// The step of the chain that answered for one family.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FontStep {
    /// The face was among the buffers the host supplied: the deck's own
    /// embedded fonts, a registered font set, or a host font scan the
    /// caller performed itself. Nothing was substituted.
    Supplied,
    /// A face installed on the machine answered for the family the deck
    /// named ([`crate::InstalledFonts`]): read only where the host turns
    /// installed faces on, and the one step whose answer depends on the
    /// machine. Nothing was substituted.
    Installed,
    /// The deck's own theme answered: an `<a:font script="…">` entry of
    /// `<a:fontScheme>` named a family that was supplied. Deterministic,
    /// because the name came out of the deck rather than off the machine.
    ThemeScript,
    /// A later family of the element's own family list answered: an SVG
    /// picture's `font-family` names several families and the first one
    /// is absent. Deterministic, because the list came out of the deck.
    Listed,
    /// A metric-compatible replacement from the mapping table answered
    /// (`Calibri` → `Carlito`).
    Mapped,
    /// A per-platform CJK fallback name answered
    /// (`Yu Gothic` → `Hiragino Sans`).
    CjkFallback,
    /// A family PowerPoint's machine draws an absent face in answered:
    /// its measured substitute or one of its Latin defaults, resolved
    /// through the faces handed in.
    System,
    /// The app set's last resort answered. The text is readable and it
    /// is not in the face the deck named.
    LastResort,
    /// Nothing answered, so the run drew nothing. Reachable only when no
    /// last-resort face could be read.
    Unresolved,
}

impl FontStep {
    /// Whether this step drew something other than the face the deck
    /// named. [`FontStep::Supplied`] and [`FontStep::Installed`] are the
    /// ones that did not.
    #[must_use]
    pub fn is_substitution(self) -> bool {
        !matches!(self, FontStep::Supplied | FontStep::Installed)
    }

    /// The step as a page names it (the viewer's status bar): one string
    /// per variant, the same across every host that sends a drawing.
    #[must_use]
    pub fn wire_name(self) -> &'static str {
        match self {
            FontStep::Supplied => "supplied",
            FontStep::Installed => "installed",
            FontStep::ThemeScript => "theme-script",
            FontStep::Mapped => "mapped",
            FontStep::CjkFallback => "cjk-fallback",
            FontStep::Listed => "listed",
            FontStep::System => "system",
            FontStep::LastResort => "last-resort",
            FontStep::Unresolved => "unresolved",
        }
    }

    /// Every step, in the order the chain reaches them.
    pub const ALL: [FontStep; 9] = [
        FontStep::Supplied,
        FontStep::Installed,
        FontStep::ThemeScript,
        FontStep::Listed,
        FontStep::Mapped,
        FontStep::CjkFallback,
        FontStep::System,
        FontStep::LastResort,
        FontStep::Unresolved,
    ];

    /// The step [`Self::wire_name`] names `name`, or `None` for a name no step has.
    #[must_use]
    pub fn from_wire_name(name: &str) -> Option<FontStep> {
        Self::ALL.into_iter().find(|step| step.wire_name() == name)
    }
}

/// One family a render asked for, and what answered it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FontSubstitution {
    /// The family the deck named.
    pub requested: String,
    /// The step that answered.
    pub step: FontStep,
    /// The family that was actually drawn with. `None` for
    /// [`FontStep::Unresolved`], where nothing was.
    pub used: Option<String>,
    /// The SHA-256 of the file the face was read from, for
    /// [`FontStep::Installed`]: the machine's file is not one the deck or
    /// the app set pins, so the row names its bytes. `None` for every
    /// other step.
    pub file: Option<[u8; 32]>,
}

/// What laying out one part asked of the faces installed on the machine:
/// the families they answered for, and every family name looked up there,
/// answered or not.
///
/// A part whose names are all outside the families an installed font
/// change added or removed lays out as it did, so a host keeps it
/// ([`Self::touches`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InstalledRecord {
    /// The [`FontStep::Installed`] rows, one per distinct answer, in the
    /// order they arrived.
    pub used: Vec<FontSubstitution>,
    /// Every family name asked of the installed faces, as
    /// [`crate::font_resolver::normalize_font_name`] spells it.
    pub asked: BTreeSet<String>,
    /// Every family name the text named, whichever face answered, as
    /// [`crate::font_resolver::normalize_font_name`] spells it: a font that arrives in the
    /// deck's own folder, or leaves it, changes how the parts that named its family are
    /// measured and drawn ([`Self::names_any`]).
    pub named: BTreeSet<String>,
}

/// The name under which a lookup of the deck's declared faces for a glyph the run's own face
/// lacks is noted among [`InstalledRecord::named`]: a part that made one is measured and drawn
/// otherwise when any font file of the deck's folder arrives or leaves, whatever family the file
/// carries. No family name normalizes to it.
pub const DECK_GLYPH_LOOKUP: &str = "\u{1}glyph-lookup";

/// Adds `row` to `rows` as a report keeps the rows it records: once, and a
/// family a face installed on the machine answered is not recorded again as
/// supplied, since a link further out that saw the name answer as itself
/// does not add a second row calling it supplied. Rows taken from several
/// reports in the order they arrived join into the rows one report would
/// hold.
pub fn keep_row(rows: &mut Vec<FontSubstitution>, row: FontSubstitution) {
    let installed = row.step == FontStep::Supplied
        && rows
            .iter()
            .any(|held| held.step == FontStep::Installed && held.requested == row.requested);
    if !installed && !rows.contains(&row) {
        rows.push(row);
    }
}

impl InstalledRecord {
    /// Adds what `other` asked and was answered, as one record taken over
    /// both would hold it.
    pub fn extend(&mut self, other: &InstalledRecord) {
        for row in &other.used {
            if !self.used.contains(row) {
                self.used.push(row.clone());
            }
        }
        self.asked.extend(other.asked.iter().cloned());
        self.named.extend(other.named.iter().cloned());
    }

    /// Whether any name this part asked for is among `families`, spelled
    /// as [`Self::asked`] spells them.
    #[must_use]
    pub fn touches(&self, families: &BTreeSet<String>) -> bool {
        !self.asked.is_disjoint(families)
    }

    /// Whether any name this part named is among `families`, spelled as [`Self::named`]
    /// spells them.
    #[must_use]
    pub fn names_any(&self, families: &BTreeSet<String>) -> bool {
        !self.named.is_disjoint(families)
    }

    /// Whether the part asked nothing of the installed faces.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.used.is_empty() && self.asked.is_empty()
    }
}

/// Collects, for one render, which step of the chain answered for each
/// family it asked for.
///
/// Shared behind an `Arc` by every resolver in the chain and by the
/// pipeline that built it, so it carries its own locking.
#[derive(Debug, Default)]
pub struct FontReport {
    /// One row per distinct answer, in the order the answers arrived:
    /// a family answered by two faces, as four CJK runs naming one
    /// Latin family and each taking its own theme entry are, leaves
    /// two rows rather than the first.
    rows: Mutex<Vec<FontSubstitution>>,
    /// Every ask that was answered by something other than the family
    /// named, counted again each time rather than once per family, so a
    /// caller can scope a slide by reading it before and after.
    events: AtomicUsize,
    /// Whether the render drew glyphs from real faces while sizing its
    /// lines with the ratio-based measurer. See
    /// [`FontReport::note_heuristic_measurement`].
    heuristic_measurement: AtomicBool,
    /// Every app-set file asked for that had not arrived, by any lookup,
    /// once each in the order first asked.
    asked: Mutex<Vec<WaitingFace>>,
    /// What the installed faces were asked and answered since the last
    /// [`FontReport::take_installed`].
    installed: Mutex<InstalledRecord>,
}

impl FontReport {
    /// An empty report.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Record that `step` answered for `requested`, drawing with `used`.
    ///
    /// The first record for a family stands: the chain is deterministic,
    /// so a later ask for the same family reaches the same step, and a
    /// caller reading the rows wants one line per family rather than one
    /// per run.
    pub fn record(&self, requested: &str, step: FontStep, used: Option<&str>) {
        if step.is_substitution() {
            self.events.fetch_add(1, Ordering::Relaxed);
        }
        let Ok(mut rows) = self.rows.lock() else {
            // A poisoned lock means another thread panicked while
            // recording. The render itself is unaffected, and losing a
            // diagnostic row is not a reason to fail it.
            return;
        };
        let row = FontSubstitution {
            requested: requested.to_string(),
            step,
            used: used.map(ToString::to_string),
            file: None,
        };
        // The drawing under way on this thread keeps the row whatever this
        // report already holds.
        drawn_fonts::note_row(&row);
        keep_row(&mut rows, row);
    }

    /// Record that an app-set face was asked for whose file has not
    /// arrived: kept for [`take_asked`](Self::take_asked), and given to the
    /// drawing under way on this thread, which decides whether its text
    /// waits for it ([`crate::DrawingFonts::recording`]).
    pub fn record_waiting(&self, waiting: WaitingFace) {
        drawn_fonts::note_waiting(&waiting);
        if let Ok(mut asked) = self.asked.lock()
            && !asked.contains(&waiting)
        {
            asked.push(waiting);
        }
    }

    /// Every app-set file asked for since the last take that had not
    /// arrived, by any lookup, emptying the list: what text measured since
    /// may be measured otherwise once one of them arrives, whether or not it
    /// waits for it.
    pub fn take_asked(&self) -> Vec<WaitingFace> {
        self.asked
            .lock()
            .map(|mut l| std::mem::take(&mut *l))
            .unwrap_or_default()
    }

    /// Record that a face installed on the machine answered for
    /// `requested`, drawing with the family `used` read from the file whose
    /// SHA-256 is `file`. The row is a [`FontStep::Installed`] row of
    /// [`Self::rows`] and of [`Self::take_installed`].
    pub fn record_installed(&self, requested: &str, used: &str, file: [u8; 32]) {
        let row = FontSubstitution {
            requested: requested.to_string(),
            step: FontStep::Installed,
            used: Some(used.to_string()),
            file: Some(file),
        };
        drawn_fonts::note_installed(&row);
        // A poisoned lock loses a diagnostic row, as in `record`.
        if let Ok(mut rows) = self.rows.lock() {
            keep_row(&mut rows, row.clone());
        }
        if let Ok(mut installed) = self.installed.lock()
            && !installed.used.contains(&row)
        {
            installed.used.push(row);
        }
    }

    /// Record that `normalized`, a family name spelled as
    /// [`crate::font_resolver::normalize_font_name`] spells it, was looked
    /// up among the faces installed on the machine, whether they answered
    /// or not.
    pub fn note_installed_ask(&self, normalized: &str) {
        drawn_fonts::note_installed_ask(normalized);
        if let Ok(mut installed) = self.installed.lock()
            && !installed.asked.contains(normalized)
        {
            installed.asked.insert(normalized.to_string());
        }
    }

    /// Record that `normalized`, a family name spelled as
    /// [`crate::font_resolver::normalize_font_name`] spells it, was looked up among the deck's
    /// own faces, whether they answered or not ([`InstalledRecord::named`]).
    pub fn note_named(&self, normalized: &str) {
        drawn_fonts::note_named(normalized);
        if let Ok(mut installed) = self.installed.lock()
            && !installed.named.contains(normalized)
        {
            installed.named.insert(normalized.to_string());
        }
    }

    /// What the installed faces were asked and answered since the last
    /// take, emptying it, so a caller laying out part by part keeps each
    /// part's record whole. The rows stay in [`Self::rows`].
    pub fn take_installed(&self) -> InstalledRecord {
        let Ok(mut installed) = self.installed.lock() else {
            return InstalledRecord::default();
        };
        std::mem::take(&mut *installed)
    }

    /// Every family the chain was asked for and what answered it, by
    /// family name. Ordered, so two runs of the same render report the
    /// same list.
    #[must_use]
    pub fn rows(&self) -> Vec<FontSubstitution> {
        let Ok(rows) = self.rows.lock() else {
            return Vec::new();
        };
        rows.clone()
    }

    /// The rows recorded since the last take, emptying the report, so a
    /// caller laying out part by part keeps each part's rows whole: a
    /// family asked for again after a take is recorded again.
    pub fn take_rows(&self) -> Vec<FontSubstitution> {
        let Ok(mut rows) = self.rows.lock() else {
            return Vec::new();
        };
        std::mem::take(&mut *rows)
    }

    /// The rows where something other than the named face answered,
    /// what a build reports and a viewer's status bar names.
    #[must_use]
    pub fn substitutions(&self) -> Vec<FontSubstitution> {
        self.rows()
            .into_iter()
            .filter(|row| row.step.is_substitution())
            .collect()
    }

    /// Whether anything at all was substituted.
    #[must_use]
    pub fn substituted(&self) -> bool {
        self.events.load(Ordering::Relaxed) > 0
    }

    /// How many asks were answered by something other than the family
    /// named, counted per ask. Read before and after a slide to tell
    /// whether that slide substituted anything.
    #[must_use]
    pub fn substitution_events(&self) -> usize {
        self.events.load(Ordering::Relaxed)
    }

    /// Record that this render draws glyphs from real font faces while
    /// measuring its lines with the ratio-based measurer.
    ///
    /// The two disagree: a line's measured width and the sum of the
    /// advances actually drawn into it differ by roughly a tenth to a
    /// seventh of the line, in either direction depending on the script.
    /// Text then overruns the box it was laid out in, or falls short of
    /// it, and nothing else in the output says so.
    ///
    /// A caller reaches this combination by handing a path-mode
    /// resolver and no font bytes: the faces are there to draw with and
    /// there is nothing to build a measurer from, so the render falls
    /// back to the ratios. Supplying the same files as measurement
    /// fonts removes the disagreement exactly.
    pub fn note_heuristic_measurement(&self) {
        self.heuristic_measurement.store(true, Ordering::Relaxed);
    }

    /// Whether [`FontReport::note_heuristic_measurement`] was recorded.
    #[must_use]
    pub fn measured_heuristically(&self) -> bool {
        self.heuristic_measurement.load(Ordering::Relaxed)
    }

    /// One line per substitution, plus the measurement mismatch when
    /// there is one, for a build log or a CLI's stderr. Empty when
    /// nothing was substituted and the measurer matched the faces.
    #[must_use]
    pub fn lines(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        if self.measured_heuristically() {
            out.push(
                "the lines were sized by ratio and the glyphs drawn from real faces, so \
                 every line is about a tenth wider or narrower than the box it was laid \
                 out in; supply the same faces as measurement fonts"
                    .to_string(),
            );
        }
        out.extend(
            self.substitutions()
                .into_iter()
                .map(|row| match (row.step, row.used) {
                    (FontStep::Unresolved, _) => format!(
                        "{}: no face was found and the text was not drawn",
                        row.requested
                    ),
                    (step, used) => format!(
                        "{}: drawn with {} ({})",
                        row.requested,
                        used.unwrap_or_else(|| "an unnamed face".to_string()),
                        match step {
                            FontStep::ThemeScript => "the document's own theme font",
                            FontStep::Mapped => "a metric-compatible replacement",
                            FontStep::CjkFallback => "a platform CJK fallback",
                            FontStep::Listed => "a later family of its own family list",
                            FontStep::System => "PowerPoint's substitute for an absent face",
                            FontStep::LastResort => "the app set's last resort",
                            FontStep::Supplied | FontStep::Installed | FontStep::Unresolved => {
                                "the supplied set"
                            }
                        }
                    ),
                }),
        );
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_with_nothing_in_it_says_nothing_was_substituted() {
        let report = FontReport::new();
        assert!(!report.substituted());
        assert_eq!(report.substitution_events(), 0);
        assert!(report.lines().is_empty());
    }

    #[test]
    fn a_supplied_face_is_a_row_but_not_a_substitution() {
        let report = FontReport::new();
        report.record("Pretendard", FontStep::Supplied, Some("Pretendard"));
        assert_eq!(report.rows().len(), 1);
        assert!(report.substitutions().is_empty());
        assert!(!report.substituted());
    }

    #[test]
    fn a_family_asked_for_again_after_a_take_is_recorded_again() {
        let report = FontReport::new();
        report.record("Calibri", FontStep::Mapped, Some("Carlito"));
        report.record("Calibri", FontStep::Mapped, Some("Carlito"));
        assert_eq!(report.take_rows().len(), 1);
        assert!(report.rows().is_empty());
        report.record("Calibri", FontStep::Mapped, Some("Carlito"));
        assert_eq!(report.take_rows().len(), 1);
    }

    #[test]
    fn the_first_answer_for_a_family_stands_and_every_ask_is_counted() {
        let report = FontReport::new();
        report.record("Nowhere Sans", FontStep::LastResort, Some("DejaVu Sans"));
        report.record("Nowhere Sans", FontStep::LastResort, Some("DejaVu Sans"));
        assert_eq!(report.substitutions().len(), 1);
        assert_eq!(report.substitution_events(), 2);
    }

    /// The mismatch is reported although no family was substituted: the
    /// faces were all there and the lines were still sized by something
    /// else.
    #[test]
    fn a_render_sized_by_ratio_says_so_even_with_nothing_substituted() {
        let report = FontReport::new();
        report.record("Pretendard", FontStep::Supplied, Some("Pretendard"));
        assert!(!report.measured_heuristically());
        assert!(report.lines().is_empty());
        report.note_heuristic_measurement();
        assert!(report.measured_heuristically());
        let lines = report.lines();
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].contains("measurement fonts"), "{}", lines[0]);
        // It is not a substitution: nothing drew in a face the deck did
        // not name.
        assert!(!report.substituted());
        assert!(report.substitutions().is_empty());
    }

    #[test]
    fn the_mismatch_line_comes_before_the_substitutions() {
        let report = FontReport::new();
        report.record("Nowhere Sans", FontStep::LastResort, Some("DejaVu Sans"));
        report.note_heuristic_measurement();
        let lines = report.lines();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].contains("laid"), "{}", lines[0]);
        assert!(lines[1].starts_with("Nowhere Sans"), "{}", lines[1]);
    }

    #[test]
    fn every_step_names_itself_in_the_lines_a_build_prints() {
        let report = FontReport::new();
        report.record("A", FontStep::ThemeScript, Some("Theme Hang"));
        report.record("B", FontStep::Mapped, Some("Carlito"));
        report.record("C", FontStep::CjkFallback, Some("Hiragino Sans"));
        report.record("D", FontStep::System, Some("Helvetica"));
        report.record("E", FontStep::LastResort, Some("DejaVu Sans"));
        report.record("F", FontStep::Unresolved, None);
        let lines = report.lines();
        assert_eq!(lines.len(), 6);
        assert!(lines[0].contains("the document's own theme font"));
        assert!(lines[5].contains("was not drawn"));
        assert_eq!(report.substitution_events(), 6);
    }

    /// One family answered two ways leaves two rows. A deck's four CJK
    /// runs all name one Latin family and each takes its own theme
    /// entry, and a report keeping the first answer per family would
    /// say the deck was drawn in one face.
    #[test]
    fn one_family_answered_two_ways_leaves_two_rows() {
        let report = FontReport::new();
        report.record("Nowhere Sans", FontStep::ThemeScript, Some("Theme Hang"));
        report.record("Nowhere Sans", FontStep::ThemeScript, Some("Theme Jpan"));
        report.record("Nowhere Sans", FontStep::ThemeScript, Some("Theme Hang"));
        let used: Vec<Option<String>> = report.rows().into_iter().map(|r| r.used).collect();
        assert_eq!(
            used,
            vec![
                Some("Theme Hang".to_string()),
                Some("Theme Jpan".to_string())
            ],
            "the rows are one per distinct answer, in order"
        );
    }

    #[test]
    fn every_step_reads_back_from_its_wire_name() {
        for step in FontStep::ALL {
            assert_eq!(FontStep::from_wire_name(step.wire_name()), Some(step));
        }
        let names: BTreeSet<&str> = FontStep::ALL.iter().map(|s| s.wire_name()).collect();
        assert_eq!(names.len(), FontStep::ALL.len(), "one name per step");
        assert_eq!(FontStep::from_wire_name("nothing"), None);
    }
}

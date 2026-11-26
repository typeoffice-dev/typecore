//! A measurer that answers a run it has already measured from memory.

use std::any::Any;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::text_model::RunProperties;
use slideglance_units::lru::BytesLru;

use crate::decoration::DecorationMetrics;
use crate::drawn_fonts::{DrawingFonts, replay};
use crate::fallback::RunGlyphs;
use crate::text_measurer::{AtomicRunBox, FaceExtents, FontStyle, StackedCell, TextMeasurer};

/// The bytes of run widths one memo keeps, letting go of the least
/// recently read first.
///
/// A deck's variety is bounded by the templates it uses rather than by
/// its length: a hundred and twenty slides of the sample deck ask 1,198
/// different run widths, and the count stops growing at ten slides. A
/// deck of long written pages asks a width per distinct run of words
/// instead, which is every paragraph it holds: opening the 288-slide
/// proposal deck left 26 MiB of them, read back by nobody once the
/// blocks they sized are cached. An edit asks the runs of the slide it
/// changed, which the most recently read 4 MiB holds.
pub const RUN_CACHE_BYTES: usize = 4 << 20;

/// A measurer that answers a run it has already measured from memory.
///
/// **The same run is asked for over and over.** Laying a deck out asks
/// 115,004 times and asks 1,198 different things; shrinking one page to
/// fit asks 137,350 times and asks 573 things nobody had asked. The
/// repetition is not a defect in any one caller - a flex layout probes
/// widths, a shrink tries sizes, and each pass re-measures the runs it
/// has already measured at the same size.
///
/// **It wraps the faces rather than sitting at the call sites**,
/// because the calls arrive by several paths. A layout asks through its
/// block cache and through the faces directly, which is how a frame, a
/// list and a table's parts measure: a slide whose blocks all hit the
/// block cache still asks the faces 440 to 1,276 times. A render asks
/// for the same words once to size the box, once to anchor them and
/// once to draw them, and a document kept across frames asks for words
/// no edit touched on every frame: drawing the thirteen elements a
/// moved list puts in other slots spent most of its time measuring
/// runs it had measured before.
///
/// # The key is the whole of the question
///
/// `OpentypeTextMeasurer::measure_run_width` reads the run's language,
/// its alternative language, its weight and slant, and builds its
/// shaping options from the whole of its properties, so **any field of
/// [`RunProperties`] can change the answer**. The key therefore carries
/// all of them, formatted, rather than the family and the size that a
/// reader might expect to be enough: a key missing a field returns a
/// confident wrong width with nothing to raise an error, which is worse
/// than measuring every time. Formatting costs 0.65 µs against a
/// measurement of 120.56 on the same run, which is half a per cent.
///
/// The memo is behind a lock rather than a cell so a measurer that may
/// cross threads still may once it is wrapped.
pub struct MemoisingMeasurer<'s, M: TextMeasurer + ?Sized = dyn TextMeasurer> {
    inner: Box<M>,
    store: Store<'s>,
}

/// Where a [`MemoisingMeasurer`] keeps its answers.
enum Store<'s> {
    /// Its own, let go of with it: one drawing's.
    Own(Box<Answers>),
    /// A [`MeasureMemo`] that outlives the measurer, under one context of it.
    Shared { memo: &'s MeasureMemo, context: u32 },
}

/// The answers one memo keeps, each list bounded by its bytes.
struct Answers {
    widths: Mutex<BytesLru<String, Held<f64>>>,
    /// Each character's advance of a run and the ascender shares of the faces drawing it:
    /// the questions a line asks beside its width, keyed as the widths are.
    advances: Mutex<BytesLru<String, Held<Vec<f64>>>>,
    decorations: Mutex<BytesLru<String, Held<Vec<DecorationMetrics>>>>,
    /// The glyphs a run is drawn with; kept only by a [`MeasureMemo`], whose drawings ask
    /// for the glyphs of the lines an edit left as they were.
    glyphs: Mutex<BytesLru<String, Held<RunGlyphs>>>,
}

impl Answers {
    fn new() -> Self {
        Self {
            widths: Mutex::new(BytesLru::new(RUN_CACHE_BYTES)),
            advances: Mutex::new(BytesLru::new(RUN_CACHE_BYTES)),
            decorations: Mutex::new(BytesLru::new(RUN_CACHE_BYTES)),
            glyphs: Mutex::new(BytesLru::new(GLYPH_CACHE_BYTES)),
        }
    }

    fn bytes(&self) -> usize {
        lock(&self.widths).bytes()
            + lock(&self.advances).bytes()
            + lock(&self.decorations).bytes()
            + lock(&self.glyphs).bytes()
    }

    fn clear(&self) {
        lock(&self.widths).clear();
        lock(&self.advances).clear();
        lock(&self.decorations).clear();
        lock(&self.glyphs).clear();
    }
}

/// An answer, with what measuring it recorded in the drawing under way
/// ([`crate::drawn_fonts`]) when the answer outlives the drawing that measured it.
#[derive(Clone)]
struct Held<V> {
    value: V,
    fonts: Option<Arc<DrawingFonts>>,
}

/// The bytes of glyph runs a [`MeasureMemo`] keeps: the lines of the elements being edited
/// (a line of forty characters holds about 6 KiB of glyphs).
pub const GLYPH_CACHE_BYTES: usize = 8 << 20;

/// How many measurer contexts a [`MeasureMemo`] tells apart before it starts again.
const MEMO_CONTEXTS: usize = 64;

/// The answers of [`MemoisingMeasurer`]s kept from one drawing to the next: a host that draws
/// the same words again and again (edit mode drawing an element at every key of a
/// composition) asks only for the runs an edit changed.
///
/// **One memo serves one font chain.** An answer depends on the faces the measurer finds,
/// so the holder keeps a memo beside the chain it draws with and calls [`Self::clear`] when
/// the chain's answers can change: a face arriving, the installed fonts changing, the chain
/// built again. Inside one chain the answers are told apart by [`Self::context`]: the
/// measurer's other inputs (a theme's script fonts, the platform), which the drawing names.
///
/// An answer measured while a face it needs had not arrived is not kept, so a drawing made
/// after the face arrives measures it again. What measuring an answer recorded in the drawing
/// under way (the families substituted, the installed faces asked) is kept with it and
/// recorded again in each drawing the answer is read in, so a drawing records what it would
/// have recorded measuring every answer itself. The chain's own report
/// ([`crate::FontReport`]) is written only when an answer is measured.
///
/// Held: at most [`RUN_CACHE_BYTES`] each of widths, advances and decoration figures and
/// [`GLYPH_CACHE_BYTES`] of glyphs, the least recently read let go first, and the lines
/// ([`Self::lines`]) the holder of the memo bounds; all released with the memo or by
/// [`Self::clear`].
pub struct MeasureMemo {
    answers: Answers,
    contexts: Mutex<Contexts>,
    asked: AtomicU64,
    measured: AtomicU64,
    lines: Box<dyn Any + Send + Sync>,
}

/// The contexts a [`MeasureMemo`] tells apart, each with its number, and the next number.
#[derive(Default)]
struct Contexts {
    held: Vec<(String, u32)>,
    next: u32,
}

impl Default for MeasureMemo {
    fn default() -> Self {
        Self::with_lines(Box::new(()))
    }
}

impl MeasureMemo {
    /// An empty memo also holding `lines`, the state of a layout built on these answers
    /// ([`TextMeasurer::memo`] hands it to the layout that measures through the memo).
    #[must_use]
    pub fn with_lines(lines: Box<dyn Any + Send + Sync>) -> Self {
        Self {
            answers: Answers::new(),
            contexts: Mutex::new(Contexts::default()),
            asked: AtomicU64::new(0),
            measured: AtomicU64::new(0),
            lines,
        }
    }

    /// The number this memo keeps the answers of measurers described by `description` under:
    /// every input of the measurer besides the font chain, so measurers that differ in one
    /// keep apart. Past [`MEMO_CONTEXTS`] descriptions the memo starts again; a number is
    /// never given twice, so the lines a layout keeps under a context let go of are never
    /// read under another.
    pub fn context(&self, description: &str) -> u32 {
        let mut contexts = self.contexts.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, id)) = contexts.held.iter().find(|(c, _)| c == description) {
            return *id;
        }
        if contexts.held.len() >= MEMO_CONTEXTS {
            contexts.held.clear();
            self.answers.clear();
        }
        // A number is never given twice, so nothing kept under a context let go of is read
        // under another.
        let id = contexts.next;
        contexts.next = contexts.next.wrapping_add(1);
        contexts.held.push((description.to_owned(), id));
        id
    }

    /// The layout state held with the answers.
    #[must_use]
    pub fn lines(&self) -> &(dyn Any + Send + Sync) {
        self.lines.as_ref()
    }

    /// How many questions the memo was asked, and how many of them reached a face: the
    /// work of the drawings made through it.
    #[must_use]
    pub fn work(&self) -> (u64, u64) {
        (
            self.asked.load(Ordering::Relaxed),
            self.measured.load(Ordering::Relaxed),
        )
    }

    /// The bytes of answers held.
    #[must_use]
    pub fn bytes(&self) -> usize {
        self.answers.bytes()
    }

    /// Lets go of every answer: the font chain's answers changed.
    pub fn clear(&self) {
        self.answers.clear();
        self.contexts
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .held
            .clear();
    }
}

impl<M: TextMeasurer + ?Sized> MemoisingMeasurer<'static, M> {
    /// `inner`, answering a run it has measured before from memory.
    #[must_use]
    pub fn new(inner: Box<M>) -> Self {
        Self {
            inner,
            store: Store::Own(Box::new(Answers::new())),
        }
    }
}

impl<'s, M: TextMeasurer + ?Sized> MemoisingMeasurer<'s, M> {
    /// `inner`, answering from `memo` what any measurer of the same `context`
    /// ([`MeasureMemo::context`]) measured through it, and keeping there what it measures.
    #[must_use]
    pub fn sharing(inner: Box<M>, memo: &'s MeasureMemo, context: u32) -> Self {
        Self {
            inner,
            store: Store::Shared { memo, context },
        }
    }

    /// The measurer this one answers for, for a question about it that is
    /// not a measurement (which faces it resolves).
    #[must_use]
    pub fn inner(&self) -> &M {
        &self.inner
    }

    fn answers(&self) -> &Answers {
        match &self.store {
            Store::Own(answers) => answers,
            Store::Shared { memo, .. } => &memo.answers,
        }
    }

    /// `key` as the store holds it: under the measurer's context in a shared memo.
    fn keyed(&self, key: String) -> String {
        match &self.store {
            Store::Own(_) => key,
            Store::Shared { context, .. } => format!("{context}\u{2}{key}"),
        }
    }

    /// The answer `memo` holds for `key`, measured by `measure` when it is new; `heap`
    /// counts the bytes the answer holds outside itself.
    fn recalled<V: Clone>(
        &self,
        memo: &Mutex<BytesLru<String, Held<V>>>,
        key: String,
        measure: impl FnOnce() -> V,
        heap: impl FnOnce(&V) -> usize,
    ) -> V {
        let key = self.keyed(key);
        let shared = match &self.store {
            Store::Own(_) => None,
            Store::Shared { memo, .. } => Some(*memo),
        };
        if let Some(shared) = shared {
            shared.asked.fetch_add(1, Ordering::Relaxed);
        }
        if let Some(known) = lock(memo).get(&key) {
            if let Some(fonts) = &known.fonts {
                replay(fonts);
            }
            return known.value.clone();
        }
        let Some(shared) = shared else {
            let value = measure();
            let bytes = key.capacity() + heap(&value) + std::mem::size_of::<(String, V)>() + 64;
            lock(memo).insert(
                key,
                Held {
                    value: value.clone(),
                    fonts: None,
                },
                bytes,
            );
            return value;
        };
        shared.measured.fetch_add(1, Ordering::Relaxed);
        // What the measurement records is kept with the answer, and handed to the drawing
        // under way as a drawing inside it hands it over.
        let (value, fonts) = DrawingFonts::recording(measure);
        if fonts.waits() {
            return value;
        }
        let fonts = (!fonts.is_empty()).then(|| Arc::new(fonts));
        let bytes = key.capacity() + heap(&value) + std::mem::size_of::<(String, V)>() + 64;
        lock(memo).insert(
            key,
            Held {
                value: value.clone(),
                fonts,
            },
            bytes,
        );
        value
    }

    /// The width of `key`, measured by `measure` when it is new.
    fn remembered(&self, key: String, measure: impl FnOnce() -> f64) -> f64 {
        self.recalled(&self.answers().widths, key, measure, |_| 0)
    }

    /// The glyphs of `key`, measured by `measure` when they are new to a shared memo; a
    /// measurer of its own measures them every time.
    fn glyphs_of(
        &self,
        key: impl FnOnce() -> String,
        measure: impl FnOnce() -> RunGlyphs,
    ) -> RunGlyphs {
        match &self.store {
            Store::Own(_) => measure(),
            Store::Shared { .. } => {
                self.recalled(&self.answers().glyphs, key(), measure, glyph_bytes)
            }
        }
    }
}

/// A memo, taken over from a holder that panicked while it held it:
/// every entry in it was a finished measurement.
fn lock<V>(memo: &Mutex<BytesLru<String, V>>) -> MutexGuard<'_, BytesLru<String, V>> {
    memo.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The bytes a list answer holds outside itself.
fn list_bytes<T>(list: &Vec<T>) -> usize {
    list.capacity() * std::mem::size_of::<T>()
}

/// The bytes a run's glyphs hold outside themselves.
fn glyph_bytes(glyphs: &RunGlyphs) -> usize {
    list_bytes(&glyphs.advances)
        + list_bytes(&glyphs.glyphs)
        + glyphs
            .glyphs
            .iter()
            .flatten()
            .map(|g| list_bytes(&g.glyphs))
            .sum::<usize>()
}

impl<M: TextMeasurer + ?Sized> TextMeasurer for MemoisingMeasurer<'_, M> {
    /// A measurer of its own answers what the measurer it wraps answers, so a layout through
    /// it may keep its lines in the memo that one shares.
    fn memo(&self) -> Option<(&MeasureMemo, u32)> {
        match &self.store {
            Store::Own(_) => self.inner.memo(),
            Store::Shared { memo, context } => Some((memo, *context)),
        }
    }

    fn measure_text_width(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> f64 {
        let key = format!(
            "w\u{1}{text}\u{1}{}\u{1}{}{}\u{1}{font_family:?}\u{1}{font_family_ea:?}",
            font_size_pt.to_bits(),
            u8::from(style.bold),
            u8::from(style.italic),
        );
        self.remembered(key, || {
            self.inner
                .measure_text_width(text, font_size_pt, style, font_family, font_family_ea)
        })
    }

    fn measure_text_width_with_chain(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
        chain: Option<&str>,
    ) -> f64 {
        let key = format!(
            "c\u{1}{text}\u{1}{}\u{1}{}{}\u{1}{font_family:?}\u{1}{font_family_ea:?}\u{1}{chain:?}",
            font_size_pt.to_bits(),
            u8::from(style.bold),
            u8::from(style.italic),
        );
        self.remembered(key, || {
            self.inner.measure_text_width_with_chain(
                text,
                font_size_pt,
                style,
                font_family,
                font_family_ea,
                chain,
            )
        })
    }

    fn measure_run_width(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> f64 {
        let key = format!(
            "r\u{1}{text}\u{1}{}\u{1}{}{}\u{1}{props:?}\u{1}{chain:?}",
            font_size_pt.to_bits(),
            u8::from(style.bold),
            u8::from(style.italic),
        );
        self.remembered(key, || {
            self.inner
                .measure_run_width(text, font_size_pt, style, props, chain)
        })
    }

    fn measure_run_advances(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> Vec<f64> {
        let key = format!(
            "a\u{1}{text}\u{1}{}\u{1}{}{}\u{1}{props:?}\u{1}{chain:?}",
            font_size_pt.to_bits(),
            u8::from(style.bold),
            u8::from(style.italic),
        );
        self.recalled(
            &self.answers().advances,
            key,
            || {
                self.inner
                    .measure_run_advances(text, font_size_pt, style, props, chain)
            },
            list_bytes,
        )
    }

    fn measure_run_glyphs(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> RunGlyphs {
        self.glyphs_of(
            || {
                format!(
                    "g\u{1}{text}\u{1}{}\u{1}{}{}\u{1}{props:?}\u{1}{chain:?}",
                    font_size_pt.to_bits(),
                    u8::from(style.bold),
                    u8::from(style.italic),
                )
            },
            || {
                self.inner
                    .measure_run_glyphs(text, font_size_pt, style, props, chain)
            },
        )
    }

    fn measure_upright_advance(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> f64 {
        let key = format!(
            "u\u{1}{text}\u{1}{}\u{1}{}{}\u{1}{props:?}\u{1}{chain:?}",
            font_size_pt.to_bits(),
            u8::from(style.bold),
            u8::from(style.italic),
        );
        self.remembered(key, || {
            self.inner
                .measure_upright_advance(text, font_size_pt, style, props, chain)
        })
    }

    fn measure_upright_glyphs(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> RunGlyphs {
        self.glyphs_of(
            || {
                format!(
                    "v\u{1}{text}\u{1}{}\u{1}{}{}\u{1}{props:?}\u{1}{chain:?}",
                    font_size_pt.to_bits(),
                    u8::from(style.bold),
                    u8::from(style.italic),
                )
            },
            || {
                self.inner
                    .measure_upright_glyphs(text, font_size_pt, style, props, chain)
            },
        )
    }

    fn get_line_height_ratio(
        &self,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> f64 {
        self.inner
            .get_line_height_ratio(font_family, font_family_ea)
    }

    fn get_ascender_ratio(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
        self.inner.get_ascender_ratio(font_family, font_family_ea)
    }

    fn face_extents(
        &self,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> Option<FaceExtents> {
        self.inner.face_extents(font_family, font_family_ea)
    }

    fn text_face_extents(&self, text: &str, props: &RunProperties) -> Vec<FaceExtents> {
        self.inner.text_face_extents(text, props)
    }

    fn stacked_cell(&self, text: &str, props: &RunProperties) -> StackedCell {
        self.inner.stacked_cell(text, props)
    }

    fn kumimoji_row(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
        self.inner.kumimoji_row(font_family, font_family_ea)
    }

    fn upright_centre(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
        self.inner.upright_centre(font_family, font_family_ea)
    }

    fn upright_glyph_centre(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
        self.inner.upright_glyph_centre(font_family, font_family_ea)
    }

    fn decoration_metrics(
        &self,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> DecorationMetrics {
        self.inner.decoration_metrics(font_family, font_family_ea)
    }

    fn drawn_decoration_metrics(
        &self,
        text: &str,
        props: &RunProperties,
    ) -> Vec<DecorationMetrics> {
        let key = format!("d\u{1}{text}\u{1}{props:?}");
        self.recalled(
            &self.answers().decorations,
            key,
            || self.inner.drawn_decoration_metrics(text, props),
            list_bytes,
        )
    }

    fn drawn_ascender_shares(&self, text: &str, props: &RunProperties) -> Vec<f64> {
        let key = format!("s\u{1}{text}\u{1}{props:?}");
        self.recalled(
            &self.answers().advances,
            key,
            || self.inner.drawn_ascender_shares(text, props),
            list_bytes,
        )
    }

    fn atomic_run_box(&self, props: &RunProperties, font_size_pt: f64) -> Option<AtomicRunBox> {
        self.inner.atomic_run_box(props, font_size_pt)
    }

    fn measures_by_ratio(&self) -> bool {
        self.inner.measures_by_ratio()
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;
    use crate::app_fonts::WaitingFace;
    use crate::decoration::UnderlineEdge;
    use crate::drawn_fonts::{Walk, note_named, note_waiting};
    use crate::text_measurer::HeuristicTextMeasurer;

    /// The heuristic measurer, counting how often it is asked for a run.
    struct Counting {
        runs: Cell<usize>,
    }

    impl TextMeasurer for Counting {
        fn measure_text_width(
            &self,
            text: &str,
            font_size_pt: f64,
            style: FontStyle,
            font_family: Option<&str>,
            font_family_ea: Option<&str>,
        ) -> f64 {
            HeuristicTextMeasurer.measure_text_width(
                text,
                font_size_pt,
                style,
                font_family,
                font_family_ea,
            )
        }

        fn measure_run_width(
            &self,
            text: &str,
            font_size_pt: f64,
            style: FontStyle,
            props: &RunProperties,
            chain: Option<&str>,
        ) -> f64 {
            self.runs.set(self.runs.get() + 1);
            HeuristicTextMeasurer.measure_run_width(text, font_size_pt, style, props, chain)
        }

        fn get_line_height_ratio(
            &self,
            font_family: Option<&str>,
            font_family_ea: Option<&str>,
        ) -> f64 {
            HeuristicTextMeasurer.get_line_height_ratio(font_family, font_family_ea)
        }

        fn get_ascender_ratio(
            &self,
            font_family: Option<&str>,
            font_family_ea: Option<&str>,
        ) -> f64 {
            HeuristicTextMeasurer.get_ascender_ratio(font_family, font_family_ea)
        }
    }

    /// A measurer whose optional answers differ from the trait's
    /// defaults, so a wrapper that takes the default gives itself away.
    struct Distinct;

    impl TextMeasurer for Distinct {
        fn measure_text_width(
            &self,
            text: &str,
            font_size_pt: f64,
            style: FontStyle,
            font_family: Option<&str>,
            font_family_ea: Option<&str>,
        ) -> f64 {
            HeuristicTextMeasurer.measure_text_width(
                text,
                font_size_pt,
                style,
                font_family,
                font_family_ea,
            )
        }

        fn get_line_height_ratio(
            &self,
            font_family: Option<&str>,
            font_family_ea: Option<&str>,
        ) -> f64 {
            HeuristicTextMeasurer.get_line_height_ratio(font_family, font_family_ea)
        }

        fn get_ascender_ratio(
            &self,
            font_family: Option<&str>,
            font_family_ea: Option<&str>,
        ) -> f64 {
            HeuristicTextMeasurer.get_ascender_ratio(font_family, font_family_ea)
        }

        fn decoration_metrics(
            &self,
            _font_family: Option<&str>,
            _font_family_ea: Option<&str>,
        ) -> DecorationMetrics {
            DecorationMetrics {
                underline_edge: UnderlineEdge::Top(0.5),
                underline_thickness: 0.25,
                strike_top: 0.75,
                strike_thickness: 0.125,
                east_asian: true,
                ..DecorationMetrics::FALLBACK
            }
        }
    }

    #[test]
    fn the_wrapper_forwards_the_answers_the_measurer_it_wraps_overrides() {
        let memo = MemoisingMeasurer::new(Box::new(Distinct));
        assert_eq!(
            memo.decoration_metrics(None, None),
            Distinct.decoration_metrics(None, None),
            "the underline and strike figures of the face, not the fallback's"
        );
        assert_ne!(
            memo.decoration_metrics(None, None),
            DecorationMetrics::FALLBACK
        );
    }

    #[test]
    fn a_run_asked_again_is_answered_from_memory_and_any_field_is_a_new_question() {
        let memo = MemoisingMeasurer::new(Box::new(Counting { runs: Cell::new(0) }));
        let props = RunProperties::default();
        let style = FontStyle::default();
        let first = memo.measure_run_width("같은 말", 12.0, style, &props, None);
        let again = memo.measure_run_width("같은 말", 12.0, style, &props, None);
        assert_eq!(first.to_bits(), again.to_bits(), "the same width");
        assert_eq!(memo.inner.runs.get(), 1, "the second ask reached no face");
        // A field of the run the faces read is part of the question.
        let other = RunProperties {
            lang: Some("ko-KR".to_owned()),
            ..RunProperties::default()
        };
        memo.measure_run_width("같은 말", 12.0, style, &other, None);
        assert_eq!(memo.inner.runs.get(), 2, "another language is measured");
        memo.measure_run_width("같은 말", 13.0, style, &props, None);
        assert_eq!(memo.inner.runs.get(), 3, "another size is measured");
    }

    #[test]
    fn the_advances_and_the_drawn_figures_of_a_run_asked_again_come_from_memory() {
        let memo = MemoisingMeasurer::new(Box::new(Counting { runs: Cell::new(0) }));
        let props = RunProperties::default();
        let style = FontStyle::default();
        let first = memo.measure_run_advances("같은 말", 12.0, style, &props, None);
        let asked = memo.inner.runs.get();
        let again = memo.measure_run_advances("같은 말", 12.0, style, &props, None);
        assert_eq!(first, again, "the same advances");
        assert_eq!(
            memo.inner.runs.get(),
            asked,
            "the second ask reached no face"
        );
        memo.measure_run_advances("같은 말", 13.0, style, &props, None);
        assert!(memo.inner.runs.get() > asked, "another size is measured");
        assert_eq!(
            memo.drawn_ascender_shares("같은 말", &props),
            memo.inner.drawn_ascender_shares("같은 말", &props)
        );
        assert_eq!(
            memo.drawn_decoration_metrics("같은 말", &props),
            memo.inner.drawn_decoration_metrics("같은 말", &props)
        );
    }

    /// The heuristic measurer, counting the runs it measures and noting, as a chain does,
    /// what it was asked: a family name looked up, and a face waiting for its file when the
    /// run's text says so.
    struct Noting {
        runs: Cell<usize>,
    }

    impl TextMeasurer for Noting {
        fn measure_text_width(
            &self,
            text: &str,
            font_size_pt: f64,
            style: FontStyle,
            font_family: Option<&str>,
            font_family_ea: Option<&str>,
        ) -> f64 {
            HeuristicTextMeasurer.measure_text_width(
                text,
                font_size_pt,
                style,
                font_family,
                font_family_ea,
            )
        }

        fn measure_run_width(
            &self,
            text: &str,
            font_size_pt: f64,
            style: FontStyle,
            props: &RunProperties,
            chain: Option<&str>,
        ) -> f64 {
            self.runs.set(self.runs.get() + 1);
            note_named(&format!("asked {text}"));
            if text.contains("waits") {
                let _walk = Walk::start();
                note_waiting(&WaitingFace {
                    file: "Waited.ttf".to_owned(),
                    group: "waited".to_owned(),
                });
            }
            HeuristicTextMeasurer.measure_run_width(text, font_size_pt, style, props, chain)
        }

        fn get_line_height_ratio(
            &self,
            font_family: Option<&str>,
            font_family_ea: Option<&str>,
        ) -> f64 {
            HeuristicTextMeasurer.get_line_height_ratio(font_family, font_family_ea)
        }

        fn get_ascender_ratio(
            &self,
            font_family: Option<&str>,
            font_family_ea: Option<&str>,
        ) -> f64 {
            HeuristicTextMeasurer.get_ascender_ratio(font_family, font_family_ea)
        }
    }

    fn noting() -> Box<Noting> {
        Box::new(Noting { runs: Cell::new(0) })
    }

    #[test]
    fn a_shared_memo_answers_a_later_measurer_and_records_in_its_drawing_what_measuring_recorded() {
        let memo = MeasureMemo::default();
        let context = memo.context("one");
        let props = RunProperties::default();
        let style = FontStyle::default();
        let first = MemoisingMeasurer::sharing(noting(), &memo, context);
        let (width, fonts) = DrawingFonts::recording(|| {
            first.measure_run_width("같은 말", 12.0, style, &props, None)
        });
        assert_eq!(first.inner.runs.get(), 1);
        let later = MemoisingMeasurer::sharing(noting(), &memo, context);
        let (again, again_fonts) = DrawingFonts::recording(|| {
            later.measure_run_width("같은 말", 12.0, style, &props, None)
        });
        assert_eq!(width.to_bits(), again.to_bits(), "the same width");
        assert_eq!(
            later.inner.runs.get(),
            0,
            "the later measurer reached no face"
        );
        assert_eq!(
            again_fonts, fonts,
            "the later drawing records what measuring recorded"
        );
        assert!(fonts.installed.named.contains("asked 같은 말"));
        assert_eq!(memo.work(), (2, 1), "two questions, one measured");
        // Another context keeps apart.
        let other = MemoisingMeasurer::sharing(noting(), &memo, memo.context("two"));
        other.measure_run_width("같은 말", 12.0, style, &props, None);
        assert_eq!(other.inner.runs.get(), 1, "another context measures");
    }

    #[test]
    fn an_answer_measured_while_a_face_waits_is_measured_again() {
        let memo = MeasureMemo::default();
        let context = memo.context("one");
        let props = RunProperties::default();
        let style = FontStyle::default();
        for round in 1..=2 {
            let measurer = MemoisingMeasurer::sharing(noting(), &memo, context);
            let (_, fonts) = DrawingFonts::recording(|| {
                measurer.measure_run_width("this waits", 12.0, style, &props, None)
            });
            assert_eq!(measurer.inner.runs.get(), 1, "round {round} measures");
            assert!(fonts.waits(), "round {round} records the wait");
        }
    }

    #[test]
    fn glyphs_are_kept_by_a_shared_memo_only() {
        let props = RunProperties::default();
        let style = FontStyle::default();
        let own = MemoisingMeasurer::new(Box::new(HeuristicTextMeasurer));
        own.measure_run_glyphs("글자", 12.0, style, &props, None);
        assert_eq!(
            lock(&own.answers().glyphs).len(),
            0,
            "a drawing's own memo keeps none"
        );
        let memo = MeasureMemo::default();
        let shared =
            MemoisingMeasurer::sharing(Box::new(HeuristicTextMeasurer), &memo, memo.context("h"));
        let glyphs = shared.measure_run_glyphs("글자", 12.0, style, &props, None);
        assert_eq!(lock(&memo.answers.glyphs).len(), 1);
        assert_eq!(
            shared.measure_run_glyphs("글자", 12.0, style, &props, None),
            glyphs,
            "the kept glyphs"
        );
        memo.clear();
        assert_eq!(memo.bytes(), 0, "cleared, the memo holds nothing");
    }

    #[test]
    fn a_context_number_is_never_given_twice() {
        let memo = MeasureMemo::default();
        let mut given: Vec<u32> = (0..=MEMO_CONTEXTS)
            .map(|n| memo.context(&format!("context {n}")))
            .collect();
        memo.clear();
        given.push(memo.context("context 0"));
        let mut distinct = given.clone();
        distinct.sort_unstable();
        distinct.dedup();
        assert_eq!(distinct.len(), given.len(), "{given:?}");
        assert_eq!(
            memo.context("context 0"),
            *given.last().expect("numbers were given"),
            "a description held keeps its number"
        );
    }
}

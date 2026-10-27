//! A measurer that answers a run it has already measured from memory.

use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::text_model::RunProperties;
use slideglance_units::lru::BytesLru;

use crate::decoration::DecorationMetrics;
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
pub struct MemoisingMeasurer<M: TextMeasurer + ?Sized = dyn TextMeasurer> {
    inner: Box<M>,
    widths: Mutex<BytesLru<String, f64>>,
    /// Each character's advance of a run, the decoration figures and the
    /// ascender shares of the faces drawing it: the questions a line asks
    /// beside its width, keyed as the widths are.
    advances: Mutex<BytesLru<String, Vec<f64>>>,
    decorations: Mutex<BytesLru<String, Vec<DecorationMetrics>>>,
}

impl<M: TextMeasurer + ?Sized> MemoisingMeasurer<M> {
    /// `inner`, answering a run it has measured before from memory.
    #[must_use]
    pub fn new(inner: Box<M>) -> Self {
        Self {
            inner,
            widths: Mutex::new(BytesLru::new(RUN_CACHE_BYTES)),
            advances: Mutex::new(BytesLru::new(RUN_CACHE_BYTES)),
            decorations: Mutex::new(BytesLru::new(RUN_CACHE_BYTES)),
        }
    }

    /// The measurer this one answers for, for a question about it that is
    /// not a measurement (which faces it resolves).
    #[must_use]
    pub fn inner(&self) -> &M {
        &self.inner
    }

    /// The width of `key`, measured by `measure` when it is new.
    fn remembered(&self, key: String, measure: impl FnOnce() -> f64) -> f64 {
        recalled(&self.widths, key, measure, |_| 0)
    }
}

/// A memo, taken over from a holder that panicked while it held it:
/// every entry in it was a finished measurement.
fn lock<V>(memo: &Mutex<BytesLru<String, V>>) -> MutexGuard<'_, BytesLru<String, V>> {
    memo.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The answer `memo` holds for `key`, measured by `measure` when it is
/// new; `heap` counts the bytes the answer holds outside itself.
fn recalled<V: Clone>(
    memo: &Mutex<BytesLru<String, V>>,
    key: String,
    measure: impl FnOnce() -> V,
    heap: impl FnOnce(&V) -> usize,
) -> V {
    if let Some(known) = lock(memo).get(&key) {
        return known.clone();
    }
    let value = measure();
    // The key's text, the answer, and the map's own entry.
    let bytes = key.capacity() + heap(&value) + std::mem::size_of::<(String, V)>() + 64;
    lock(memo).insert(key, value.clone(), bytes);
    value
}

/// The bytes a list answer holds outside itself.
fn list_bytes<T>(list: &Vec<T>) -> usize {
    list.capacity() * std::mem::size_of::<T>()
}

impl<M: TextMeasurer + ?Sized> TextMeasurer for MemoisingMeasurer<M> {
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
        recalled(
            &self.advances,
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
        self.inner
            .measure_run_glyphs(text, font_size_pt, style, props, chain)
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
        self.inner
            .measure_upright_glyphs(text, font_size_pt, style, props, chain)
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

    fn stacked_cell(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> StackedCell {
        self.inner.stacked_cell(font_family, font_family_ea)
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
        recalled(
            &self.decorations,
            key,
            || self.inner.drawn_decoration_metrics(text, props),
            list_bytes,
        )
    }

    fn drawn_ascender_shares(&self, text: &str, props: &RunProperties) -> Vec<f64> {
        let key = format!("s\u{1}{text}\u{1}{props:?}");
        recalled(
            &self.advances,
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
    use crate::decoration::UnderlineEdge;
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
}

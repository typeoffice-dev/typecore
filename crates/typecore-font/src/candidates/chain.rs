//! The ordered steps of a font chain and the chain a run is resolved through.

use super::*;

/// One step of the chain: where a candidate comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChainStep {
    /// The typeface the run itself names, with its platform CJK chain.
    Supplied,
    /// The OSS-mapped name of that typeface, with its own CJK chain.
    Mapped,
    /// The metric-compatible fallback of that typeface: the built-in
    /// table's target where this crate holds metrics for it
    /// ([`crate::fallback_metrics::get_metrics_fallback_font`]).
    ///
    /// It maps through [`crate::mapping::DEFAULT_FONT_MAPPING`] and not
    /// through the table the chain is built with, so a caller that empties
    /// or overrides the table still finds the built-in target here, pushed
    /// without the CJK chain the mapped step gives it. This step, not
    /// [`Self::Siblings`], is why an empty table leaves the built-in
    /// targets in the chain. The caller's table is deliberately ignored
    /// here: this step reads its own fixed table beside the caller's
    /// mapping, so a caller that empties or overrides that mapping cannot
    /// also remove the metric-compatible fallback.
    MetricsFallback,
    /// Up to two static-catalogue siblings closest in proportion.
    ///
    /// A rule of its own rather than a second copy of the mapping table:
    /// the pool is the catalogue's faces cut for the same script with the
    /// same letterform, ranked by
    /// [`crate::font_metric::metric_distance`] over PANOSE and OS/2
    /// proportions, and a family the catalogue does not hold has no
    /// siblings. It often names the table's target anyway, because a
    /// target is either a metric clone of its source (`Calibri` →
    /// `Carlito`, `Arial` → `Arimo`) or the one Noto face of the source's
    /// script and style (`Source Han Sans JP` → `Noto Sans JP`,
    /// `Source Han Sans KR` → `Noto Sans KR`, `PingFang SC` →
    /// `Noto Sans SC`, `PingFang TC` → `Noto Sans TC`), and either sits
    /// nearest in proportion. Where the catalogue holds a closer face the
    /// two part: `Times New Roman` gives `Liberation Serif` and `Times`,
    /// `Dotum` gives `Gulim` and `NanumGothic`. A sibling already in the
    /// chain is not pushed again, so an overlap adds nothing to it.
    Siblings,
    /// The platform's Latin defaults, once, after every typeface.
    LatinDefaults,
    /// The theme's `<a:font script="…">` faces, once, after the
    /// defaults, each with its CJK chain and its mapped name.
    ThemeScript,
}

impl ChainStep {
    /// The step's name, as a condition file writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Supplied => "supplied",
            Self::Mapped => "mapped",
            Self::MetricsFallback => "metrics_fallback",
            Self::Siblings => "siblings",
            Self::LatinDefaults => "latin_defaults",
            Self::ThemeScript => "theme_script",
        }
    }

    /// The step with that name.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        ChainOrder::DEFAULT
            .steps()
            .iter()
            .copied()
            .find(|step| step.name() == name)
    }

    /// Whether the step runs once per typeface the run names, rather
    /// than once for the whole chain.
    pub(super) const fn per_typeface(self) -> bool {
        matches!(
            self,
            Self::Supplied | Self::Mapped | Self::MetricsFallback | Self::Siblings
        )
    }
}

/// The order the six steps are walked in: every step exactly once.
///
/// The per-typeface steps run for each typeface in the order they
/// appear here, and the two whole-chain steps run after them in the
/// order they appear here. [`ChainOrder::DEFAULT`] is the order the
/// chain has always had, and a chain built with it is the same list a
/// chain built before the order existed was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChainOrder([ChainStep; 6]);

impl ChainOrder {
    /// The order: the run's own families, each with its mapping, its
    /// metric-compatible fallback and its siblings; then the platform's
    /// Latin defaults; then the theme's script entries.
    pub const DEFAULT: Self = Self([
        ChainStep::Supplied,
        ChainStep::Mapped,
        ChainStep::MetricsFallback,
        ChainStep::Siblings,
        ChainStep::LatinDefaults,
        ChainStep::ThemeScript,
    ]);

    /// An order, refused when a step is missing or repeated.
    ///
    /// # Errors
    ///
    /// When the six are not each there once.
    pub fn new(steps: [ChainStep; 6]) -> Result<Self, String> {
        for expected in Self::DEFAULT.0 {
            let count = steps.iter().filter(|s| **s == expected).count();
            if count != 1 {
                return Err(format!(
                    "chain order names `{}` {count} times; each of the six steps goes once",
                    expected.name()
                ));
            }
        }
        Ok(Self(steps))
    }

    /// The steps, in order.
    #[must_use]
    pub const fn steps(&self) -> &[ChainStep; 6] {
        &self.0
    }
}

impl Default for ChainOrder {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// What a chain is built with: the substitution table, the platform
/// whose Latin defaults and CJK fallbacks join it, and the order its
/// steps are walked in. Passed as one value wherever the three travel,
/// so a fourth would join it here and not one more positional argument
/// through every renderer.
#[derive(Debug, Clone, Copy)]
pub struct FontChain<'a> {
    /// The PPTX family to OSS family table.
    pub mapping: &'a FontMapping,
    /// The platform's Latin defaults and CJK fallback tables.
    pub cjk_platform: CjkPlatform,
    /// The order the steps are walked in.
    pub order: &'a ChainOrder,
    /// How far a character the face the chain ends in lacks steps.
    /// Not a step of the chain, but a decision the face's user makes
    /// at the same moment, and it travels here so it is not one more
    /// positional argument through every renderer.
    pub missing_glyph: MissingGlyphAdvance,
    /// When a run drawn in the face is kerned. Travels here for the
    /// same reason.
    pub kern_threshold: KernThreshold,
    /// The measurer the lines were measured with, when it holds fallback
    /// faces a host fetched: the family
    /// [`OpentypeTextMeasurer::handed_family`] names for a run's slots
    /// leads that run's chain, so the page paints in the face the line
    /// was measured in. `None` leaves the chain as the steps build it.
    pub measured_in: Option<&'a OpentypeTextMeasurer>,
    /// The run the chain is written for, when the writer knows its text:
    /// with [`Self::measured_in`], every face that measurer takes one of
    /// the run's characters from because the run's own face lacks it is
    /// named right after the run's own face, so the page draws those
    /// characters in the face the line was measured in. `None` leaves
    /// the chain as the steps and the handed faces build it.
    pub run: Option<MeasuredRun<'a>>,
}

/// The text and the question a run's line was measured with: its style
/// and its two families, as [`OpentypeTextMeasurer::faced_segments`]
/// takes them.
#[derive(Debug, Clone, Copy)]
pub struct MeasuredRun<'a> {
    /// The characters the chain is written for.
    pub text: &'a str,
    /// The run's weight and slant.
    pub style: FontStyle,
    /// The run's Latin family.
    pub font_family: Option<&'a str>,
    /// The run's East Asian family.
    pub font_family_ea: Option<&'a str>,
    /// The run's `lang`, which gives its quotation marks their slot.
    pub lang: Option<&'a str>,
}

impl<'a> FontChain<'a> {
    /// The chain as it has always been built: the default order, the
    /// face's own missing-glyph advance, the deck's kerning.
    #[must_use]
    pub const fn new(mapping: &'a FontMapping, cjk_platform: CjkPlatform) -> Self {
        Self {
            mapping,
            cjk_platform,
            order: &ChainOrder::DEFAULT,
            missing_glyph: MissingGlyphAdvance::Face,
            kern_threshold: KernThreshold::Deck,
            measured_in: None,
            run: None,
        }
    }

    /// The same chain written for `run`: see [`Self::run`].
    #[must_use]
    pub const fn with_run(self, run: MeasuredRun<'a>) -> Self {
        Self {
            run: Some(run),
            ..self
        }
    }

    /// The same chain led, for each run, by the handed fallback face
    /// `measurer` measures that run in.
    #[must_use]
    pub const fn with_measured_in(self, measurer: &'a OpentypeTextMeasurer) -> Self {
        Self {
            measured_in: Some(measurer),
            ..self
        }
    }

    /// The same chain walked in `order`.
    #[must_use]
    pub const fn with_order(self, order: &'a ChainOrder) -> Self {
        Self { order, ..self }
    }

    /// The same chain stepping a missing character by `missing_glyph`.
    #[must_use]
    pub const fn with_missing_glyph(self, missing_glyph: MissingGlyphAdvance) -> Self {
        Self {
            missing_glyph,
            ..self
        }
    }

    /// The same chain kerning as `kern_threshold` says.
    #[must_use]
    pub const fn with_kern_threshold(self, kern_threshold: KernThreshold) -> Self {
        Self {
            kern_threshold,
            ..self
        }
    }
}

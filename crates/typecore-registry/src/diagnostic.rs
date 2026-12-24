//! The diagnostic record (`docs/design/agent-authoring.md`, diagnostics): one shape for
//! every mistake the source transform, the JSX runtime, the registry, the lint and the
//! layout report. The CLI, the language server and MCP serialize this record as it is.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Serialize};

use typecore_model::facets::{FacetViolation, Facets, Kind as FacetKind};
use typecore_model::language::Language;

use crate::fix_kind::FixKind;
use crate::node::{ElementPath, Node, Shared, Source};

/// How much a diagnostic stops: an `Error` keeps the deck from being built.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, JsonSchema)]
pub enum Severity {
    Error,
    Warning,
    Info,
}

/// Whether a fix may be applied without asking (`docs/design/agent-authoring.md`, fix
/// grades).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, JsonSchema)]
pub enum Applicability {
    MachineApplicable,
    MaybeIncorrect,
}

/// What kind of check a code belongs to (`docs/design/agent-authoring.md`, the diagnostic
/// record): the family column of 「코드 목록」. A reader groups diagnostics by it.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum Family {
    Layout,
    Style,
    Composition,
    Accessibility,
    Terms,
    Plan,
    Data,
    Structure,
    Variants,
    Library,
    Source,
}

macro_rules! codes {
    ($( $variant:ident = $text:literal, $severity:ident, $family:ident, $type_expressible:literal, $group:ident; )*) => {
        #[allow(non_upper_case_globals)]
        impl Code {
            $( pub const $variant: Code = Code($text); )*

            /// Every code, in the order of the design's table, then the `lint-` codes in the
            /// order of the lint profile's table.
            pub const ALL: &'static [Code] = &[$( Code::$variant, )*];
        }

        /// Every code's row, in the order of [`Code::ALL`].
        const SPECS: &[CodeSpec] = &[$(
            CodeSpec {
                code: Code::$variant,
                name: stringify!($variant),
                severity: Severity::$severity,
                family: Family::$family,
                type_expressible: $type_expressible,
            },
        )*];

        codes!(@split [] [] $( $group $variant; )*);
    };
    (@split [$($core:ident)*] [$($slides:ident)*] core $variant:ident; $($rest:tt)*) => {
        codes!(@split [$($core)* $variant] [$($slides)*] $($rest)*);
    };
    (@split [$($core:ident)*] [$($slides:ident)*] slides $variant:ident; $($rest:tt)*) => {
        codes!(@split [$($core)*] [$($slides)* $variant] $($rest)*);
    };
    (@split [$($core:ident)*] [$($slides:ident)*]) => {
        /// The codes the shared mechanisms report, whatever the product.
        pub const CORE_CODES: &[CodeSpec] = &[$( spec(Code::$core), )*];

        /// The codes a presentation adds to the shared ones.
        pub const PRESENTATION_CODES: &[CodeSpec] = &[$( spec(Code::$slides), )*];
    };
}

/// What a diagnostic is about: the closed list of 「코드 목록」, its `lint-<rule>` row spelled
/// out as the codes of the lint profile's rules. It travels as its kebab-case text; the shared
/// codes are [`CORE_CODES`] and a product registers its own ([`crate::ProductComponents`]).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Code(&'static str);

/// A code's row: its severity, family and whether TypeScript reports the same mistake.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CodeSpec {
    pub code: Code,
    /// The name the code goes by in Rust (`KeyDuplicate`).
    pub name: &'static str,
    pub severity: Severity,
    pub family: Family,
    pub type_expressible: bool,
}

/// The row of `code` in [`SPECS`], at compile time.
const fn spec(code: Code) -> CodeSpec {
    let mut i = 0;
    while i < SPECS.len() {
        if same_text(SPECS[i].code.0, code.0) {
            return SPECS[i];
        }
        i += 1;
    }
    panic!("a code without a row")
}

const fn same_text(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

impl Code {
    /// The row of the code.
    fn spec(self) -> &'static CodeSpec {
        SPECS
            .iter()
            .find(|s| s.code.0 == self.0)
            .unwrap_or_else(|| unreachable!("every code has a row"))
    }

    /// The code as it travels: `prop-unknown`.
    pub fn as_str(self) -> &'static str {
        self.0
    }

    /// The severity the design's table gives the code. Where the table makes it depend on the
    /// case (`layout-off-slide`, `font-substituted`), this is the first one it names, and the
    /// producer sets the record's own severity.
    pub fn severity(self) -> Severity {
        self.spec().severity
    }

    /// The family the design's table gives the code.
    pub fn family(self) -> Family {
        self.spec().family
    }

    /// Whether TypeScript already reports the same mistake in an editor that runs tsserver:
    /// the language server sends such a code only when the client asks for it
    /// (its `reportTypeExpressible` setting); the CLI and MCP always do.
    pub fn type_expressible(self) -> bool {
        self.spec().type_expressible
    }
}

impl fmt::Debug for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.spec().name)
    }
}

codes! {
    Syntax = "syntax", Error, Source, false, core;
    ModuleUnresolved = "module-unresolved", Error, Source, false, core;
    ComponentUnknown = "component-unknown", Error, Source, false, core;
    PropUnknown = "prop-unknown", Error, Source, true, core;
    PropConflict = "prop-conflict", Error, Source, false, core;
    ValueInvalid = "value-invalid", Error, Source, true, core;
    ChildNotAllowed = "child-not-allowed", Error, Source, false, core;
    ChildAmbiguous = "child-ambiguous", Error, Source, false, core;
    ChildCount = "child-count", Error, Source, false, core;
    TextNotAllowed = "text-not-allowed", Error, Source, true, core;
    UnitMissing = "unit-missing", Error, Source, true, core;
    UnitInvalid = "unit-invalid", Error, Source, true, core;
    ValueRange = "value-range", Error, Source, false, core;
    EnumInvalid = "enum-invalid", Error, Source, true, core;
    ColourInvalid = "colour-invalid", Error, Source, false, core;
    RequiredMissing = "required-missing", Error, Source, true, core;
    AdjustPartial = "adjust-partial", Error, Source, false, core;
    AdjustUnknown = "adjust-unknown", Error, Source, true, core;
    LayoutUnknown = "layout-unknown", Error, Source, false, slides;
    PlaceholderUnpaired = "placeholder-unpaired", Warning, Source, false, slides;
    KeyDuplicate = "key-duplicate", Error, Source, false, core;
    ReferenceDangling = "reference-dangling", Error, Source, false, core;
    ChartRangeOutside = "chart-range-outside", Warning, Source, false, core;
    AssetMissing = "asset-missing", Error, Source, false, core;
    PreservedInvalid = "preserved-invalid", Error, Source, false, core;
    PartInvalid = "part-invalid", Error, Source, false, core;
    LibraryInvalid = "library-invalid", Error, Library, false, core;
    DesignUnknown = "design-unknown", Error, Library, true, core;
    DesignAlias = "design-alias", Info, Library, false, core;
    DesignContentHidden = "design-content-hidden", Info, Library, false, core;
    DesignNeedsContract = "design-needs-contract", Error, Library, false, core;
    FrameInBox = "frame-in-box", Error, Layout, false, core;
    LayoutEstimated = "layout-estimated", Info, Layout, false, core;
    LayoutOverflow = "layout-overflow", Warning, Layout, false, core;
    LayoutOffSlide = "layout-off-slide", Error, Layout, false, slides;
    LayoutOverlap = "layout-overlap", Warning, Layout, false, core;
    GapBelowLimit = "gap-below-limit", Error, Layout, false, core;
    LayoutItemsOverflow = "layout-items-overflow", Warning, Layout, false, core;
    LayoutItemsShrunk = "layout-items-shrunk", Info, Layout, false, core;
    FontSubstituted = "font-substituted", Warning, Layout, false, core;
    Density = "density", Warning, Composition, false, core;
    StyleDivergent = "style-divergent", Warning, Style, false, core;
    OverrideRedundant = "override-redundant", Info, Style, false, core;
    HexTheme = "hex-theme", Warning, Style, false, core;
    ContrastLow = "contrast-low", Warning, Accessibility, false, core;
    ContrastThemeSlot = "contrast-theme-slot", Warning, Accessibility, false, core;
    LetterSpacingCjk = "letter-spacing-cjk", Warning, Style, false, core;
    LinePitchTight = "line-pitch-tight", Warning, Style, false, core;
    AlignmentDrift = "alignment-drift", Warning, Layout, false, core;
    SizeUnanchored = "size-unanchored", Warning, Style, false, core;
    RepetitionRun = "repetition-run", Warning, Composition, false, core;
    RhythmBreathingDense = "rhythm-breathing-dense", Warning, Composition, false, core;
    PlanInvalid = "plan-invalid", Error, Plan, false, core;
    PlanSlideMissing = "plan-slide-missing", Warning, Plan, false, slides;
    PlanSlideUnplanned = "plan-slide-unplanned", Warning, Plan, false, slides;
    PlanTitleMismatch = "plan-title-mismatch", Warning, Plan, false, core;
    MorphUnpaired = "morph-unpaired", Warning, Structure, false, slides;
    DeckTypesStale = "deck-types-stale", Info, Source, false, slides;
    AltTextMissing = "alt-text-missing", Warning, Accessibility, false, core;
    SlideTitleMissing = "slide-title-missing", Warning, Accessibility, false, slides;
    SlideTitleDuplicate = "slide-title-duplicate", Info, Accessibility, false, slides;
    ReadingOrder = "reading-order", Warning, Accessibility, false, core;
    TableHeaderMissing = "table-header-missing", Warning, Accessibility, false, core;
    ComparisonUnequal = "comparison-unequal", Warning, Composition, false, core;
    FocusCompeting = "focus-competing", Warning, Composition, false, core;
    TermVariant = "term-variant", Warning, Terms, false, core;
    TermTranslation = "term-translation", Warning, Terms, false, core;
    TermSpellingSplit = "term-spelling-split", Info, Terms, false, core;
    GlossaryInvalid = "glossary-invalid", Error, Terms, false, core;
    DataMissing = "data-missing", Error, Data, false, core;
    DataFormat = "data-format", Error, Data, false, core;
    DataEncoding = "data-encoding", Error, Data, false, core;
    DataRefInvalid = "data-ref-invalid", Error, Data, false, core;
    DataColumnMissing = "data-column-missing", Error, Data, false, core;
    DataValueMissing = "data-value-missing", Warning, Data, false, core;
    DataValueError = "data-value-error", Warning, Data, false, core;
    DataType = "data-type", Warning, Data, false, core;
    FootnoteUnplaced = "footnote-unplaced", Warning, Structure, false, core;
    AgendaHighlightUnknown = "agenda-highlight-unknown", Warning, Structure, false, core;
    TranslationMissing = "translation-missing", Warning, Variants, false, core;
    TranslationStale = "translation-stale", Warning, Variants, false, core;
    OverrideUnresolved = "override-unresolved", Warning, Variants, false, core;
    VariantInvalid = "variant-invalid", Error, Variants, false, core;
    LibraryUpdateAvailable = "library-update-available", Info, Library, false, core;
    LibraryVersionUnknown = "library-version-unknown", Error, Library, false, core;
    LibraryTextMissing = "library-text-missing", Warning, Library, false, core;
    KitInvalid = "kit-invalid", Error, Library, false, slides;
    BatchInvalid = "batch-invalid", Error, Data, false, core;
    BatchValueType = "batch-value-type", Error, Data, false, core;
    BatchNameDuplicate = "batch-name-duplicate", Error, Data, false, core;
    BatchRangeBelow = "batch-range-below", Warning, Data, false, core;
    ImportRenamed = "import-renamed", Warning, Source, false, core;
    LintImportScope = "lint-import-scope", Error, Source, false, core;
    LintStatementSubset = "lint-statement-subset", Warning, Source, false, core;
    LintExpressionSubset = "lint-expression-subset", Warning, Source, false, core;
    LintConvenienceFirst = "lint-convenience-first", Warning, Source, false, core;
    LintLibraryFirst = "lint-library-first", Warning, Source, false, core;
    LintMapKey = "lint-map-key", Warning, Source, false, core;
}

impl fmt::Display for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A text that names no code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownCode(pub String);

impl fmt::Display for UnknownCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} is not a diagnostic code", self.0)
    }
}

impl std::error::Error for UnknownCode {}

impl FromStr for Code {
    type Err = UnknownCode;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Code::ALL
            .iter()
            .copied()
            .find(|c| c.as_str() == s)
            .ok_or_else(|| UnknownCode(s.to_string()))
    }
}

impl Serialize for Code {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl JsonSchema for Code {
    fn schema_name() -> Cow<'static, str> {
        "Code".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        let codes: Vec<&str> = Code::ALL.iter().map(|c| c.as_str()).collect();
        json_schema!({
            "description": "What a diagnostic is about, as its kebab-case text.",
            "type": "string",
            "enum": codes,
        })
    }
}

/// One edit of a source: the range from `line:column` to `end_line:end_column` (from 1,
/// columns in UTF-16 code units, the end exclusive) becomes `text`.
///
/// An edit with `create` set makes the file `file`, which the deck must not have yet, hold
/// `text`; its range is `1:1` to `1:1`. An edit without `create` of a file the deck does not
/// have is refused, so a mistyped path never makes a module. An edit with `delete` set takes
/// the file `file`, which the deck has, out of the deck; its range is `1:1` to `1:1`, its text
/// empty, and no other edit of the request touches that file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SourceEdit {
    pub file: String,
    pub line: u32,
    pub column: u32,
    pub end_line: u32,
    pub end_column: u32,
    pub text: String,
    /// Whether the edit creates `file`.
    #[serde(default, skip_serializing_if = "is_false")]
    pub create: bool,
    /// Whether the edit takes `file` out of the deck.
    #[serde(default, skip_serializing_if = "is_false")]
    pub delete: bool,
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// A fix: what it does (its kind and the values the kind's text names), the source edits that
/// make it and whether it may be applied unasked. `title` is derived: the kind's English text
/// with the values, made when the fix is, so the record reads alone; a reader that shows the
/// fix in another language makes its text from `kind` and `args`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Fix {
    /// What the fix does.
    pub kind: FixKind,
    /// The values the kind's text names, by name: source text shown as written (a prop's name,
    /// a value, a path).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub args: BTreeMap<String, String>,
    /// Derived: the kind's English text with `args`.
    title: String,
    pub edits: Vec<SourceEdit>,
    pub applicability: Applicability,
}

impl Fix {
    /// The fix of `kind` with the values `args`, made by `edits`.
    #[must_use]
    pub fn new(
        kind: FixKind,
        args: &[(&str, &str)],
        edits: Vec<SourceEdit>,
        applicability: Applicability,
    ) -> Self {
        Fix {
            kind,
            args: args
                .iter()
                .map(|(n, v)| ((*n).to_string(), (*v).to_string()))
                .collect(),
            title: kind.text(Language::English, args),
            edits,
            applicability,
        }
    }

    /// What the fix does, in English: the record's `title`.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// What the fix does, in `language`.
    #[must_use]
    pub fn title_in(&self, language: Language) -> String {
        let args: Vec<(&str, &str)> = self
            .args
            .iter()
            .map(|(n, v)| (n.as_str(), v.as_str()))
            .collect();
        self.kind.text(language, &args)
    }
}

/// The JSX element a diagnostic is about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ElementRef {
    pub component: String,
    pub key: Option<String>,
    /// Where the element stands in the evaluated tree, or, for a component the JSX runtime
    /// refused, where it would have stood; left out for an element no evaluation placed.
    #[serde(default, skip_serializing_if = "ElementPath::is_empty")]
    pub path: ElementPath,
}

/// A range a value has to be in, the input of `value-range` and `layout-overflow` fixes.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct ExpectedRange {
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub unit: Option<String>,
}

/// What a `layout-` diagnostic measured with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
pub enum Measured {
    /// The deck's and the app's font files.
    Faces,
    /// An estimate, with no font file.
    Estimate,
}

/// A diagnostic (`docs/design/agent-authoring.md`, the diagnostic record).
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Diagnostic {
    pub code: Code,
    /// The code's family, which [`Diagnostic::new`] takes from the code.
    pub family: Family,
    pub severity: Severity,
    /// Where it was written; `None` for what no source states (a file the deck lacks).
    pub source: Option<Source>,
    /// The call positions of the function components the element was built in,
    /// innermost first.
    pub call_stack: Vec<Source>,
    pub element: Option<ElementRef>,
    pub prop: Option<String>,
    pub message: String,
    /// What would have been taken: allowed values, units, keys, children.
    pub expected: Vec<String>,
    pub expected_range: Option<ExpectedRange>,
    /// The value written.
    pub actual: Option<String>,
    pub measured: Option<Measured>,
    /// How much taller than its box the text is, in EMU (`layout-overflow`).
    pub overflow: Option<i64>,
    pub fixes: Vec<Fix>,
}

impl Diagnostic {
    /// A diagnostic of `code` at its table severity, with no position.
    pub fn new(code: Code, message: impl Into<String>) -> Self {
        Diagnostic {
            code,
            family: code.family(),
            severity: code.severity(),
            source: None,
            call_stack: Vec::new(),
            element: None,
            prop: None,
            message: message.into(),
            expected: Vec::new(),
            expected_range: None,
            actual: None,
            measured: None,
            overflow: None,
            fixes: Vec::new(),
        }
    }

    /// Placed where `site` was written.
    pub fn at(mut self, site: impl Into<Site>) -> Self {
        let site = site.into();
        if self.source.is_none() {
            self.source = site.source;
        }
        if self.call_stack.is_empty() {
            self.call_stack = site.call_stack;
        }
        if self.element.is_none() {
            self.element = site.element;
        }
        self
    }

    pub fn severity(mut self, severity: Severity) -> Self {
        self.severity = severity;
        self
    }

    pub fn prop(mut self, prop: impl Into<String>) -> Self {
        self.prop = Some(prop.into());
        self
    }

    pub fn expected<I, S>(mut self, expected: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.expected = expected.into_iter().map(Into::into).collect();
        self
    }

    pub fn actual(mut self, actual: impl Into<String>) -> Self {
        self.actual = Some(actual.into());
        self
    }

    pub fn expected_range(mut self, range: ExpectedRange) -> Self {
        self.expected_range = Some(range);
        self
    }

    /// How much taller than its box the text is, in EMU.
    pub fn overflow(mut self, emu: i64) -> Self {
        self.overflow = Some(emu);
        self
    }

    pub fn fix(mut self, fix: Fix) -> Self {
        self.fixes.push(fix);
        self
    }

    pub fn is_error(&self) -> bool {
        self.severity == Severity::Error
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(s) = &self.source {
            write!(f, "{s}: ")?;
        }
        write!(f, "{} [{}]", self.message, self.code)
    }
}

/// A problem found below the place that knows where it was written: a code, a message
/// and what the diagnostic adds, placed by the caller.
#[derive(Debug, Clone, PartialEq)]
pub struct Problem(Box<Diagnostic>);

impl Problem {
    pub fn new(code: Code, message: impl Into<String>) -> Self {
        Problem(Box::new(Diagnostic::new(code, message)))
    }

    fn map(self, f: impl FnOnce(Diagnostic) -> Diagnostic) -> Self {
        Problem(Box::new(f(*self.0)))
    }

    pub fn prop(self, prop: impl Into<String>) -> Self {
        self.map(|d| d.prop(prop))
    }

    pub fn expected<I, S>(self, expected: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.map(|d| d.expected(expected))
    }

    pub fn actual(self, actual: impl Into<String>) -> Self {
        self.map(|d| d.actual(actual))
    }

    pub fn expected_range(self, range: ExpectedRange) -> Self {
        self.map(|d| d.expected_range(range))
    }

    /// The same problem with `context` before its message (`"title: "`).
    pub fn context(mut self, context: impl fmt::Display) -> Self {
        self.0.message = format!("{context}: {}", self.0.message);
        self
    }

    pub fn message(&self) -> &str {
        &self.0.message
    }

    pub fn code(&self) -> Code {
        self.0.code
    }

    /// The diagnostic, placed where `site` was written.
    pub fn at(self, site: impl Into<Site>) -> Diagnostic {
        self.0.at(site)
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} [{}]", self.0.message, self.0.code)
    }
}

/// Where a diagnostic was written: a source position with the call stack and element
/// that go with it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Site {
    pub source: Option<Source>,
    pub call_stack: Vec<Source>,
    pub element: Option<ElementRef>,
}

impl From<&Shared> for Site {
    fn from(node: &Shared) -> Self {
        Site::from(&**node)
    }
}

impl From<&Node> for Site {
    fn from(node: &Node) -> Self {
        Site {
            source: node.source.clone(),
            call_stack: node.call_stack.clone(),
            element: Some(ElementRef {
                component: node.component.clone(),
                key: node.key.clone(),
                path: node.path.clone(),
            }),
        }
    }
}

impl From<Option<&Source>> for Site {
    fn from(source: Option<&Source>) -> Self {
        Site {
            source: source.cloned(),
            ..Site::default()
        }
    }
}

impl From<Option<Source>> for Site {
    fn from(source: Option<Source>) -> Self {
        Site {
            source,
            ..Site::default()
        }
    }
}

/// The candidates nearest `wanted` by edit distance, nearest first, at most `limit` of
/// them, and only those a reader would take for a misspelling (distance at most a third
/// of the longer name, and at least 1).
pub fn nearest<'c, I>(wanted: &str, candidates: I, limit: usize) -> Vec<String>
where
    I: IntoIterator<Item = &'c str>,
{
    let wanted_lower = wanted.to_lowercase();
    let mut scored: Vec<(usize, &str)> = candidates
        .into_iter()
        .filter(|c| *c != wanted)
        .filter_map(|c| {
            let d = distance(&wanted_lower, &c.to_lowercase());
            let bound = (wanted.chars().count().max(c.chars().count()) / 3).max(1);
            (d <= bound).then_some((d, c))
        })
        .collect();
    scored.sort();
    scored.dedup();
    scored
        .into_iter()
        .take(limit)
        .map(|(_, c)| c.to_string())
        .collect()
}

/// The Levenshtein distance between two texts, by character.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    let mut current = vec![0; b.len() + 1];
    for (i, ca) in a.chars().enumerate() {
        current[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let substitution = previous[j] + usize::from(ca != *cb);
            current[j + 1] = substitution.min(previous[j + 1] + 1).min(current[j] + 1);
        }
        std::mem::swap(&mut previous, &mut current);
    }
    previous[b.len()]
}

/// The edits that wrap the element written at `source` in `<wrapper>`: an opening tag
/// before it and a closing tag after it. `None` when the source records no end.
pub fn wrap_edits(source: &Source, wrapper: &str) -> Option<Vec<SourceEdit>> {
    if (source.end_line, source.end_column) <= (source.line, source.column) {
        return None;
    }
    let at = |line, column, text: String| SourceEdit {
        file: source.file.clone(),
        line,
        column,
        end_line: line,
        end_column: column,
        text,
        create: false,
        delete: false,
    };
    Some(vec![
        at(source.line, source.column, format!("<{wrapper}>")),
        at(source.end_line, source.end_column, format!("</{wrapper}>")),
    ])
}

/// A value outside its simple type as `value-range`: the type's forms as what would have
/// been taken, and the range when the type is one numeric range with inclusive bounds and
/// the value is not a list (whose item, not the value, the range would bound).
pub fn value_range(violation: &FacetViolation) -> Problem {
    let problem = Problem::new(Code::ValueRange, violation.to_string())
        .prop(violation.facets.attr)
        .actual(violation.value.as_str())
        .expected(violation.forms());
    match numeric_range(violation.facets).filter(|_| violation.item.is_none()) {
        Some(range) => problem.expected_range(range),
        None => problem,
    }
}

/// The range a simple type takes when it has one member that is an integer or a decimal
/// with inclusive bounds. An exclusive bound is no value a fix could clip to.
fn numeric_range(facets: &Facets) -> Option<ExpectedRange> {
    let [member] = facets.any_of else {
        return None;
    };
    let (min, max) = match member.kind {
        FacetKind::Integer { min, max } => (min.map(|v| v as f64), max.map(|v| v as f64)),
        FacetKind::Decimal { min, max } => {
            if min.is_some_and(|b| !b.inclusive) || max.is_some_and(|b| !b.inclusive) {
                return None;
            }
            (min.map(|b| b.value), max.map(|b| b.value))
        }
        _ => return None,
    };
    Some(ExpectedRange {
        min,
        max,
        unit: None,
    })
}

#[cfg(test)]
mod tests;

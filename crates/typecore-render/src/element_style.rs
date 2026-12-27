//! How one element is drawn other than as its document states it: in recoloured fills, lines
//! and text, in another text format, or with its words or its crop as edits not built yet leave
//! them. Each is one element's overrides, keyed by its element key.

use typecore_color::{ResolvedColor, Rgb};
use typecore_font::text_model::{Paragraph, RunProperties, TextBody, UnderlineType};
use typecore_model::resolve::AppliedLine;
use typecore_text::applied::ParagraphPaint;
use typecore_units::Pt;

use crate::boxes::edit::ElementFrame;
use crate::boxes::shape_edit::CropRect;
use crate::spec::line::LineFill;
use crate::spec::{FillSpec, OutlineSpec, Paints};
use crate::text::Composed;

/// The size a run stating none is set at, in pt.
const UNSTATED_SIZE_PT: f64 = 18.0;

/// The sizes `a:rPr@sz` allows (`a:ST_TextFontSize`, 1 to 4000 pt), which a size factor keeps
/// the text within.
const MIN_SIZE_PT: f64 = 1.0;
const MAX_SIZE_PT: f64 = 4000.0;

/// A colour an element rests in, made into the one it is drawn in.
pub type Recolour<'a> = &'a dyn Fn(ResolvedColor) -> ResolvedColor;

/// Which of an element's text a text colour is asked for: the paragraph (from 0), and, where
/// the text is drawn by word and letter (the render options' `text_units`), the word and the
/// letter of it (each from 0 within the paragraph).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TextAt {
    pub paragraph: usize,
    pub word: Option<usize>,
    pub letter: Option<usize>,
}

/// How an element is drawn other than as its document states it. Each field left
/// `None` draws that part as stated.
#[derive(Clone, Copy, Default)]
pub struct ElementStyle<'a> {
    /// The fill drawn solid in the colour this makes of the fill's own: a solid fill's colour,
    /// a gradient's first stop, a pattern's foreground.
    pub fill: Option<Recolour<'a>>,
    /// Whether the fill is drawn (`fill.on`): `Some(true)` draws a shape stating none filled
    /// with [`ElementStyle::fill`] made of white, `Some(false)` draws it unfilled.
    pub fill_on: Option<bool>,
    /// The line drawn solid in the colour this makes of the line's own.
    pub line: Option<Recolour<'a>>,
    /// Whether the line is drawn (`stroke.on`): `Some(true)` draws a shape stating none
    /// outlined at the default width in [`ElementStyle::line`] made of black.
    pub line_on: Option<bool>,
    /// The colour each part of the text is drawn in, made of the one it states.
    pub text: Option<&'a dyn Fn(TextAt, ResolvedColor) -> ResolvedColor>,
    /// The text bold or not, italic or not, underlined with a single line or not.
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<bool>,
    /// The text's size, a factor of its own.
    pub size: Option<f64>,
    /// The face family the text is set in.
    pub family: Option<&'a str>,
    /// Parts of the text in a format of their own (a word or a letter an effect plays unit by
    /// unit), over the format above; each part's runs are split from the rest and the text laid
    /// out again, as PowerPoint 16.114 lays out a shape whose text it emboldens or grows.
    pub parts: &'a [FormatPart<'a>],
    /// A 3D model posed in its embedded animation (`animId`) at a share of its length, 0 to 1.
    pub animation: Option<(usize, f64)>,
}

/// A part of an element's text in a format of its own ([`ElementStyle::parts`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FormatPart<'a> {
    /// The paragraph, from 0, and its characters.
    pub paragraph: usize,
    pub chars: (usize, usize),
    pub format: TextFormat<'a>,
}

/// A text format: each field `None` leaves that of the text as it stands.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TextFormat<'a> {
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<bool>,
    /// The size, a factor of its own.
    pub size: Option<f64>,
    pub family: Option<&'a str>,
}

impl ElementStyle<'_> {
    /// The fill drawn for `fill`, the fill the document states.
    pub(crate) fn fill(&self, fill: FillSpec) -> FillSpec {
        if self.fill_on == Some(false) {
            return FillSpec::None;
        }
        let base = match &fill {
            FillSpec::Solid(c) => Some(*c),
            FillSpec::Gradient(g) => g.stops.first().map(|s| s.color),
            FillSpec::Pattern(p) => Some(p.foreground),
            FillSpec::Picture(_) | FillSpec::None => None,
            FillSpec::Unsupported(_) => return fill,
        };
        match (self.fill, base) {
            (Some(recolour), Some(base)) => FillSpec::Solid(recolour(base)),
            (Some(recolour), None) if self.fill_on == Some(true) => {
                FillSpec::Solid(recolour(opaque(255, 255, 255)))
            }
            _ => fill,
        }
    }

    /// The line drawn for `outline`, the line the document states as `line`.
    pub(crate) fn outline(
        &self,
        outline: Option<OutlineSpec>,
        line: &AppliedLine<'_>,
    ) -> Option<OutlineSpec> {
        if self.line_on == Some(false) {
            return None;
        }
        let Some(recolour) = self.line else {
            return outline;
        };
        match outline {
            Some(mut o) => {
                let base = match &o.fill {
                    LineFill::Solid(c) => *c,
                    LineFill::Gradient(g) => g.stops.first().map_or(opaque(0, 0, 0), |s| s.color),
                    LineFill::Pattern(p) => p.foreground,
                };
                o.fill = LineFill::Solid(recolour(base));
                Some(o)
            }
            None if self.line_on == Some(true) => Some(Paints::painted(
                line,
                LineFill::Solid(recolour(opaque(0, 0, 0))),
            )),
            None => None,
        }
    }

    /// The format of the whole text.
    fn whole(&self) -> TextFormat<'_> {
        TextFormat {
            bold: self.bold,
            italic: self.italic,
            underline: self.underline,
            size: self.size,
            family: self.family,
        }
    }

    /// `body`'s runs in the text format the style asks, and `paints` (each run's paint, run for
    /// run) split with them where a part's format starts or ends inside a run.
    pub(crate) fn text_format(&self, body: &mut TextBody, paints: &mut [ParagraphPaint<'_>]) {
        let whole = self.whole();
        for run in body.paragraphs.iter_mut().flat_map(|p| p.runs.iter_mut()) {
            whole.apply(&mut run.properties);
        }
        for (index, paragraph) in body.paragraphs.iter_mut().enumerate() {
            let parts: Vec<&FormatPart<'_>> =
                self.parts.iter().filter(|p| p.paragraph == index).collect();
            if parts.is_empty() {
                continue;
            }
            let paint = paints.get_mut(index);
            split_runs(paragraph, paint, &parts);
        }
    }
}

impl TextFormat<'_> {
    /// `props` in this format.
    fn apply(&self, props: &mut RunProperties) {
        if let Some(bold) = self.bold {
            props.bold = Some(bold);
        }
        if let Some(italic) = self.italic {
            props.italic = Some(italic);
        }
        if let Some(underline) = self.underline {
            props.underline = Some(if underline {
                UnderlineType::Single
            } else {
                UnderlineType::None
            });
        }
        if let Some(factor) = self.size.filter(|f| f.is_finite()) {
            let size = props.font_size.map_or(UNSTATED_SIZE_PT, |s| s.0);
            props.font_size = Some(Pt((size * factor).clamp(MIN_SIZE_PT, MAX_SIZE_PT)));
        }
        if let Some(family) = self.family {
            props.font_family = Some(family.to_owned());
            props.font_family_ea = Some(family.to_owned());
        }
    }
}

/// `paragraph`'s runs split where a part of `parts` starts or ends inside one, each run inside
/// a part in its format, and `paint`'s runs split alike. A field's run is not split: it takes a
/// part's format when the part covers it whole.
fn split_runs(
    paragraph: &mut Paragraph,
    mut paint: Option<&mut ParagraphPaint<'_>>,
    parts: &[&FormatPart<'_>],
) {
    let mut cuts: Vec<usize> = parts.iter().flat_map(|p| [p.chars.0, p.chars.1]).collect();
    cuts.sort_unstable();
    cuts.dedup();
    let mut runs = Vec::with_capacity(paragraph.runs.len());
    let mut run_paints = Vec::new();
    let mut start = 0;
    for (r, run) in paragraph.runs.drain(..).enumerate() {
        let chars: Vec<char> = run.text.chars().collect();
        let end = start + chars.len();
        let run_paint = paint.as_ref().and_then(|p| p.runs.get(r).cloned());
        let mut pieces = vec![start];
        if run.field_type.is_none() {
            pieces.extend(cuts.iter().copied().filter(|&c| c > start && c < end));
        }
        pieces.push(end);
        for pair in pieces.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let mut piece = run.clone();
            piece.text = chars[a - start..b - start].iter().collect();
            for part in parts {
                if part.chars.0 <= a && b <= part.chars.1 && a < b {
                    part.format.apply(&mut piece.properties);
                }
            }
            runs.push(piece);
            if let Some(p) = &run_paint {
                run_paints.push(p.clone());
            }
        }
        start = end;
    }
    paragraph.runs = runs;
    if let Some(paint) = paint.as_mut()
        && !run_paints.is_empty()
    {
        paint.runs = run_paints;
    }
}

/// An opaque colour.
fn opaque(r: u8, g: u8, b: u8) -> ResolvedColor {
    ResolvedColor {
        rgb: Rgb { r, g, b },
        alpha: 1.0,
    }
}

/// The frame and the crop not built yet of a picture, or of the picture a shape is filled with:
/// what crop mode shows while a crop handle is dragged and until the build of the crop comes
/// back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CropShown {
    /// The picture's frame, in its parent's space, px.
    pub frame: ElementFrame,
    pub src: CropRect,
    /// Whether the parts of the picture its outline cuts off are drawn too, in grey.
    pub hidden: bool,
}

/// An element drawn with edits not built yet: its words with an input method's composition and
/// the edits whose build has not come back, or a picture with the crop being dragged. `edits`
/// are made in order, the last being the composition; each range is a place of the words as the
/// edits before it left them.
#[derive(Clone, Copy, Debug)]
pub struct Composing<'a> {
    /// The element drawn so.
    pub key: &'a str,
    /// The table cell (row, grid column) whose words they are; `None` for a shape's body.
    pub cell: Option<(usize, usize)>,
    pub edits: &'a [Composed<'a>],
    /// Whether the build fits the element's text when it builds the edits, writing the
    /// settings of a body that shrinks to fit and the frame of a shape that resizes to its
    /// text. Without it they are drawn as written, as the build leaves them.
    pub refit: bool,
    /// The frame and the crop a picture is drawn with in place of the document's; `None` for
    /// an element drawn in its own.
    pub crop: Option<CropShown>,
}

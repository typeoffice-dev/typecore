//! Every glyph a page shows, where its origin stands, in which font and
//! at what size, and the text it reads as: the reader for a PDF this
//! project did not write (PowerPoint's, through macOS Quartz) as much as
//! for one it did.
//!
//! The page's content is interpreted, not pattern-matched: `q`/`Q` save
//! and restore the graphics and text state, `cm` concatenates onto the
//! CTM, `BT` resets the text matrices, `Tm`, `Td`, `TD`, `T*`, `'` and
//! `"` move them, and every glyph shown by `Tj`, `TJ`, `'` or `"` is
//! placed by the text rendering matrix and then advanced by its width,
//! `Tc`, `Tw` (single-byte code 32 only), the horizontal scaling `Tz`
//! and the `TJ` adjustments. `Ts` lifts the origin. Form XObjects are
//! followed with their `/Matrix`. Path construction and `W`/`W*` are
//! followed for their bounds only, so a shading painted through a clip
//! is recorded as a [`ShadedClip`].

use std::collections::BTreeMap;

use crate::document::{Document, PageEntry};
use crate::font::{Code, Font};
use crate::glyph_error::GlyphError;
use crate::paint::{Path, ShadedClip, shaded_clip};
use crate::syntax::{Dict, Lexer, Value};
use crate::text_state::{IDENTITY, State, Text, apply, multiply};

mod show;

use show::text_string;

/// CSS pixels per point: a slide is drawn at 96 dpi and a PDF's user
/// space unit is 1/72 in.
const PX_PER_PT: f64 = 96.0 / 72.0;

/// How deep form XObjects may nest before the reader stops.
const MAX_FORM_DEPTH: usize = 16;

/// One glyph a page shows.
#[derive(Debug, Clone, PartialEq)]
pub struct Glyph {
    /// The character code the string shows (a CID for a composite font).
    pub code: u32,
    /// The text the glyph reads as: the font's `ToUnicode` answer, or
    /// the `ActualText` of the marked-content span it opens. A glyph
    /// inside such a span after its first reads as the empty string, as
    /// does one no map covers.
    pub text: String,
    /// The font's `BaseFont` with the subset tag stripped
    /// (`AAAAAC+Calibri-Bold` reads `Calibri-Bold`).
    pub font: String,
    /// The font's resource name on the page (`TT2`, `F1`).
    pub resource: String,
    /// The size the glyph is drawn at, in points: the `Tf` size times the
    /// vertical scale of the text and current transformation matrices.
    pub size_pt: f64,
    /// The glyph's origin in the page's default user space (points,
    /// y up). For a vertical font it is the glyph's horizontal origin,
    /// the point its outline is placed from.
    pub x_pt: f64,
    /// See [`Glyph::x_pt`].
    pub y_pt: f64,
    /// The origin at 96 dpi from the media box's top-left corner (CSS
    /// pixels, y down), the space a slide's SVG is drawn in. The page's
    /// `/Rotate` is not applied.
    pub x_px: f64,
    /// See [`Glyph::x_px`].
    pub y_px: f64,
    /// The glyph's own advance (its width from the font, times the font
    /// size and horizontal scaling), as a distance in user space, points.
    /// `Tc`, `Tw` and `TJ` adjustments are not in it.
    pub advance_pt: f64,
    /// Which text object (`BT` … `ET`) on the page drew it, counted from 0.
    pub object: usize,
    /// Drawn in a rendering mode that paints nothing (3, or 7 with no
    /// clip after it), as a text layer over outlines is.
    pub invisible: bool,
    /// Drawn through a vertical (`Identity-V`) font.
    pub vertical: bool,
}

/// One page's glyphs.
#[derive(Debug, Clone, PartialEq)]
pub struct GlyphPage {
    /// The page's position in the document, from 1.
    pub number: usize,
    /// `[x0 y0 x1 y1]`, the page's media box, normalised.
    pub media_box: [f64; 4],
    /// The page's `/Rotate`, in degrees; not applied to the coordinates.
    pub rotate: i64,
    /// Every glyph in the order the content stream shows them.
    pub glyphs: Vec<Glyph>,
    /// Every region a shading was painted through a clip path, in
    /// content order: text drawn as filled outlines shows here and not
    /// in [`GlyphPage::glyphs`].
    pub shaded_clips: Vec<ShadedClip>,
}

/// Every page's glyphs, in document order.
///
/// # Errors
///
/// The file is not PDF syntax, has no page tree, uses a stream filter
/// other than Flate, a composite font encoded through a CMap other than
/// `Identity-H`/`Identity-V`, or a form that nests past the reader's
/// limit; see [`GlyphError`].
pub fn read_glyphs(pdf: &[u8]) -> Result<Vec<GlyphPage>, GlyphError> {
    let document = Document::parse(pdf)?;
    let pages = document.pages()?;
    let mut out = Vec::with_capacity(pages.len());
    for (index, page) in pages.iter().enumerate() {
        out.push(read_page(&document, page, index + 1)?);
    }
    Ok(out)
}

fn read_page(
    document: &Document,
    page: &PageEntry,
    number: usize,
) -> Result<GlyphPage, GlyphError> {
    let content = match page.dict.get("Contents") {
        None => Vec::new(),
        Some(value @ Value::Ref(..)) => match document.resolve(value)? {
            Value::Array(parts) => concatenate(document, &parts)?,
            _ => document.stream_of(value)?,
        },
        Some(Value::Array(parts)) => concatenate(document, parts)?,
        Some(_) => {
            return Err(GlyphError::Malformed {
                what: format!("page {number}: its /Contents"),
            });
        }
    };
    let mut reader = Reader {
        document,
        media_box: page.media_box,
        fonts: BTreeMap::new(),
        glyphs: Vec::new(),
        shaded_clips: Vec::new(),
        objects: 0,
        page_resources: page.resources.clone(),
    };
    let mut state = State::default();
    reader.run(&content, &page.resources, &mut state, 0)?;
    Ok(GlyphPage {
        number,
        media_box: page.media_box,
        rotate: page.rotate,
        glyphs: reader.glyphs,
        shaded_clips: reader.shaded_clips,
    })
}

/// Content streams of one page joined, a blank between each.
fn concatenate(document: &Document, parts: &[Value]) -> Result<Vec<u8>, GlyphError> {
    let mut out = Vec::new();
    for part in parts {
        out.extend(document.stream_of(part)?);
        out.push(b'\n');
    }
    Ok(out)
}

/// One open marked-content span: its `ActualText`, and whether a glyph
/// has taken it yet.
struct Span {
    actual_text: Option<String>,
    taken: bool,
}

struct Reader<'a> {
    document: &'a Document,
    media_box: [f64; 4],
    /// Fonts already read, by object number (or by resource name for a
    /// font dictionary given directly).
    fonts: BTreeMap<String, Font>,
    glyphs: Vec<Glyph>,
    shaded_clips: Vec<ShadedClip>,
    objects: usize,
    /// The page's resources, which a form stating none of its own reads.
    page_resources: Dict,
}

impl Reader<'_> {
    #[allow(clippy::too_many_lines)]
    fn run(
        &mut self,
        content: &[u8],
        resources: &Dict,
        state: &mut State,
        depth: usize,
    ) -> Result<(), GlyphError> {
        if depth > MAX_FORM_DEPTH {
            return Err(GlyphError::NestingTooDeep);
        }
        let mut lexer = Lexer::new(content, 0);
        let mut operands: Vec<Value> = Vec::new();
        let mut saved: Vec<State> = Vec::new();
        let mut text = Text::new();
        let mut spans: Vec<Span> = Vec::new();
        let mut path = Path::default();
        while let Some(value) = lexer.next_value()? {
            let Value::Keyword(op) = value else {
                operands.push(value);
                continue;
            };
            let num = |index: usize| operands.get(index).and_then(Value::as_num).unwrap_or(0.0);
            match op.as_str() {
                "q" => saved.push(state.clone()),
                "Q" => {
                    if let Some(previous) = saved.pop() {
                        *state = previous;
                    }
                }
                "cm" => {
                    let matrix = [num(0), num(1), num(2), num(3), num(4), num(5)];
                    state.ctm = multiply(&matrix, &state.ctm);
                }
                "m" | "l" => path.point(&state.ctm, num(0), num(1)),
                "c" => {
                    for pair in [0, 2, 4] {
                        path.point(&state.ctm, num(pair), num(pair + 1));
                    }
                }
                "v" | "y" => {
                    for pair in [0, 2] {
                        path.point(&state.ctm, num(pair), num(pair + 1));
                    }
                }
                "re" => path.rectangle(&state.ctm, num(0), num(1), num(2), num(3)),
                "W" | "W*" => path.clip(),
                "n" | "f" | "F" | "f*" | "S" | "s" | "B" | "B*" | "b" | "b*" => {
                    state.clip = path.end(state.clip);
                }
                "sh" => {
                    if let Some(bounds) = state.clip {
                        self.shaded_clips
                            .push(shaded_clip(bounds, &self.media_box, PX_PER_PT));
                    }
                }
                "BT" => text = Text::new(),
                "ET" => self.objects += 1,
                "Tc" => state.char_spacing = num(0),
                "Tw" => state.word_spacing = num(0),
                "Tz" => state.horizontal_scale = num(0) / 100.0,
                "TL" => state.leading = num(0),
                "Ts" => state.rise = num(0),
                #[allow(clippy::cast_possible_truncation)]
                "Tr" => state.render_mode = num(0) as i64,
                "Tf" => {
                    state.font = operands
                        .first()
                        .and_then(Value::as_name)
                        .map(str::to_string);
                    state.font_size = num(1);
                }
                "Tm" => {
                    text.matrix = [num(0), num(1), num(2), num(3), num(4), num(5)];
                    text.line = text.matrix;
                }
                "Td" => text.next_line(num(0), num(1)),
                "TD" => {
                    state.leading = -num(1);
                    text.next_line(num(0), num(1));
                }
                "T*" => text.next_line(0.0, -state.leading),
                "Tj" => {
                    if let Some(Value::Str(bytes)) = operands.first() {
                        self.show(bytes, resources, state, &mut text, &mut spans)?;
                    }
                }
                "'" => {
                    text.next_line(0.0, -state.leading);
                    if let Some(Value::Str(bytes)) = operands.first() {
                        self.show(bytes, resources, state, &mut text, &mut spans)?;
                    }
                }
                "\"" => {
                    state.word_spacing = num(0);
                    state.char_spacing = num(1);
                    text.next_line(0.0, -state.leading);
                    if let Some(Value::Str(bytes)) = operands.get(2) {
                        self.show(bytes, resources, state, &mut text, &mut spans)?;
                    }
                }
                "TJ" => {
                    if let Some(Value::Array(items)) = operands.first() {
                        for item in items {
                            match item {
                                Value::Str(bytes) => {
                                    self.show(bytes, resources, state, &mut text, &mut spans)?;
                                }
                                Value::Num(adjust) => {
                                    self.adjust(*adjust, resources, state, &mut text)?;
                                }
                                _ => {}
                            }
                        }
                    }
                }
                "BMC" => spans.push(Span {
                    actual_text: None,
                    taken: false,
                }),
                "BDC" => {
                    let properties = match operands.get(1) {
                        Some(Value::Dict(dict)) => Some(dict.clone()),
                        Some(Value::Name(name)) => self
                            .document
                            .dict(resources.get("Properties"))?
                            .and_then(|all| all.get(name).cloned())
                            .map(|value| self.document.dict(Some(&value)))
                            .transpose()?
                            .flatten(),
                        _ => None,
                    };
                    let actual_text = match properties.as_ref().and_then(|p| p.get("ActualText")) {
                        Some(Value::Str(bytes)) => Some(text_string(bytes)),
                        _ => None,
                    };
                    spans.push(Span {
                        actual_text,
                        taken: false,
                    });
                }
                "EMC" => {
                    spans.pop();
                }
                "Do" => {
                    if let Some(name) = operands.first().and_then(Value::as_name) {
                        self.form(name, resources, state, depth)?;
                    }
                }
                "BI" => {
                    // The inline image's dictionary runs to `ID`; its data
                    // is skipped whole.
                    loop {
                        match lexer.next_value()? {
                            Some(Value::Keyword(word)) if word == "ID" => break,
                            Some(_) => {}
                            None => {
                                return Err(GlyphError::Syntax {
                                    offset: lexer.pos(),
                                    what: "an inline image with no `ID`".to_string(),
                                });
                            }
                        }
                    }
                    lexer.skip_inline_image()?;
                }
                _ => {}
            }
            operands.clear();
        }
        Ok(())
    }
}

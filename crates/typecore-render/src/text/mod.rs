//! A shape's text drawn: its body laid out by `typeslides-text`
//! ([`typecore_text::drawn`]) in the frame its `a:bodyPr` turns, its runs
//! painted (SlideGlance 1's text group).
//!
//! Every glyph is the one the measurer shaped when it measured the line,
//! so the words drawn are the words the layout measured; render adds only
//! paint and the frame's turn.

mod budget;
mod compose;
mod decoration;
#[cfg(test)]
mod decoration_tests;
mod effects;
#[cfg(test)]
mod effects_tests;
mod faces;
mod fill;
mod gradient;
#[cfg(test)]
mod gradient_tests;
mod links;
mod math;
#[cfg(test)]
mod math_tests;
mod paint;
mod reflection;
#[cfg(test)]
mod reflection_tests;
mod runs;
#[cfg(test)]
mod units_tests;
mod warp;
#[cfg(test)]
mod warp_tests;

pub(crate) use budget::{PAGE_CHARACTERS, TEXT_PAST_PAGE, of_runs};
pub use compose::Composed;
pub(crate) use compose::compose;
pub use faces::Faces;
pub(crate) use fill::RunFills;
use links::RunLinks;
pub(crate) use runs::Painter;

use std::cell::OnceCell;
use std::collections::BTreeMap;
use std::ops::Range;

use typecore_color::ResolvedColor;

use typecore_draw::{Affine, Clip, EdgeMode, FillRule, Group, Item, NodeKey, Path, Rect};
use typecore_font::text_model::{AutoFit, BodyProperties, TextBody};
use typecore_font::{
    AdvanceGrid, CjkPlatform, FontMapping, FontResolver, Kinsoku, MemoisingMeasurer,
    PairedTextMeasurer, ScriptFontContext, TextMeasurer,
};
use typecore_model::element::{ElementText, ElementView};
use typecore_model::geometry::warp as warp_definition;
use typecore_model::relationship::Relationship;
use typecore_model::resolve::Theme;
use typecore_text::applied::{ParagraphPaint, script_fonts};
use typecore_text::autofit::NormalFit;
use typecore_text::body::MeasureContext;
use typecore_text::drawn::marks::line_end_spaces;
use typecore_text::drawn::{DrawRequest, DrawnBody, DrawnGlyph, DrawnLine, DrawnPiece, draw_body};
use typecore_text::drawn::{
    char_boxes::CharBox, char_boxes::char_boxes, char_boxes::drawn_offsets,
};
use typecore_text::drawn::{frame::BodyFrame, frame::ShapeBox};
use typecore_text::drawn::{item_breaks::ItemBreakFinding, item_breaks::item_breaks};
use typecore_text::editing::EditBody;
use typecore_text::leaf::TextLeaf;
use typecore_text::math_measurer::equation_source;
use typecore_text::text_block::{PX_PER_PT, SINGLE_LINE_PITCH_EM};
use typecore_text::units::{TextUnit, paragraph_units};
use typecore_text::{EquationFace, LayoutMemo, MathMeasurer};
use typecore_units::Emu;

use crate::boxes::shape_edit::WarpFrame;
use crate::element_style::TextAt;
use crate::error::RenderError;
use crate::fields::{FieldContext, format_field};
use crate::fill::Notes;
use crate::geometry::Geometry;
use crate::inheritance::Inheritance;
use crate::renderer::{
    Part, Place, Renderer, TextRangeBox, TextUnitPlace, letter_key, paragraph_key, word_key,
};
use crate::shape::has_text;
use crate::spec::Paints;
use crate::transform::Frame;
use crate::ui_language::UiLanguage;

/// Why a shape's text is not drawn when no fonts were given.
pub(crate) const TEXT_WITHOUT_FONTS: &str = "shape text (no fonts given to draw it in)";

/// Far enough above and below that no line of any body reaches it: a body
/// cut at its frame's sides runs on above and below it.
const CLIP_REACH: f64 = 100_000.0;

/// The faces text is measured and drawn in.
#[derive(Clone, Copy)]
pub struct TextFonts<'a> {
    /// The resolver chain every run finds its faces through: the chain the
    /// layout measured the words with (`typecore_font::deck_resolver`).
    pub resolver: &'a dyn FontResolver,
    /// The substitution table from Office families to the font set's.
    pub mapping: &'a FontMapping,
    /// Whose glyph-link lists a character the run's face lacks is looked up
    /// in.
    pub platform: CjkPlatform,
}

/// What a page's text is drawn with, as a font chain made for a build lends it: the text
/// half of a product's drawing options.
#[derive(Clone, Copy, Default)]
pub struct TextOptions<'a> {
    /// The faces text is measured and drawn in; `None` draws no text.
    pub text: Option<TextFonts<'a>>,
    /// What the drawings through [`Self::text`]'s faces keep from one drawing to the next
    /// ([`LayoutMemo`]); `None` keeps nothing past one drawing. The drawing is the same
    /// either way.
    pub text_memo: Option<&'a LayoutMemo>,
    /// The language of the text the renderer provides itself, such as a chart's display-unit
    /// label.
    pub ui_language: UiLanguage,
}

/// What every text body of one page is drawn with.
pub struct TextState<'a> {
    pub fonts: TextFonts<'a>,
    pub equations: EquationFace<'a>,
    pub kinsoku: Kinsoku,
    pub fields: FieldContext,
    /// What the drawings through these faces keep from one to the next ([`LayoutMemo`]).
    pub memo: Option<&'a LayoutMemo>,
}

impl<'a> TextState<'a> {
    pub fn new(fonts: TextFonts<'a>, kinsoku: Kinsoku, fields: FieldContext) -> Self {
        let resolver = fonts.resolver;
        Self {
            fonts,
            equations: EquationFace::new(move || equation_source(Some(resolver))),
            kinsoku,
            fields,
            memo: None,
        }
    }

    /// The same faces, keeping what their drawings measure and lay out in `memo`.
    pub fn with_memo(mut self, memo: Option<&'a LayoutMemo>) -> Self {
        self.memo = memo;
        self
    }

    /// The measurer the words of a part whose theme names `script` are measured and drawn
    /// with: its runs measured once each, in this drawing or, through the memo, in any
    /// drawing before it, their advances on `grid`.
    fn measurer<'m>(
        &'m self,
        script: &'m ScriptFontContext,
        grid: AdvanceGrid,
    ) -> MemoisingMeasurer<'m, dyn TextMeasurer + 'm> {
        let fonts = self.fonts;
        let paired = PairedTextMeasurer::new(fonts.resolver, script, fonts.mapping, fonts.platform)
            .with_advance_grid(grid);
        let math: Box<dyn TextMeasurer + 'm> =
            Box::new(MathMeasurer::new(Box::new(paired), &self.equations));
        match self.memo {
            // Everything the measurer answers from besides the chain: the theme's script
            // fonts, the platform whose glyph links it reads and the grid.
            Some(memo) => {
                let context = memo
                    .measure()
                    .context(&format!("{script:?}\u{1}{:?}\u{1}{grid:?}", fonts.platform));
                MemoisingMeasurer::sharing(math, memo.measure(), context)
            }
            None => MemoisingMeasurer::new(math),
        }
    }
}

/// The steps the advances of a body's letters stand on: eighths of a point in a shape's words, and
/// the 200ths a chart's take in the words of a diagram's drawing, which stand at their faces' own
/// advances (`BodyProperties::face_lines`; PowerPoint 16.114).
fn grid_of(body: &BodyProperties) -> AdvanceGrid {
    if body.face_lines {
        AdvanceGrid::TwoHundredths
    } else {
        AdvanceGrid::Eighths
    }
}

/// A measure context over `state`'s faces, for a part drawing with `theme`, handed to `f`:
/// the measurer the layout measures that part's words with.
pub fn measuring<R>(
    state: &TextState<'_>,
    theme: &Theme<'_>,
    f: impl FnOnce(&mut MeasureContext<'_>) -> R,
) -> R {
    let script = script_fonts(theme);
    let mut ctx = MeasureContext::new(
        Box::new(state.measurer(&script, AdvanceGrid::Eighths)),
        state.kinsoku.clone(),
    );
    f(&mut ctx)
}

/// `body` (and `paints`, run for run) with its fields printed and `edits` made: the words as
/// an element drawn with edits not built yet shows them ([`Renderer::composing`](crate::renderer::Renderer::composing)). The
/// edits count the characters a field prints, so they are made after it prints.
pub fn composed_body<'a>(
    body: &mut TextBody,
    paints: &mut Vec<ParagraphPaint<'a>>,
    edits: &[Composed<'_>],
    fields: &FieldContext,
) {
    print_fields(body, fields);
    compose(body, paints, edits);
}

/// The words of `shape` with `edits` made, as [`composed_body`] makes them, its paint beside
/// them; a shape that states no body composes into the empty one its first letter starts, so
/// that a composition with no edits records that body's caret for the words about to be typed
/// (only the element composed pays for it, never a drawing of the page).
fn composed_shape_body<'a>(
    state: &TextState<'_>,
    inheritance: &dyn Inheritance<'a>,
    shape: &ElementView<'a>,
    edits: &[Composed<'_>],
) -> Result<Option<(TextBody, Vec<ParagraphPaint<'a>>)>, RenderError> {
    let stated = inheritance.text_body(shape)?;
    let Some(mut body) =
        stated.map_or_else(|| inheritance.empty_text_body(shape), |b| Ok(Some(b)))?
    else {
        return Ok(None);
    };
    let mut paints = inheritance.text_paint(shape)?.unwrap_or_default();
    composed_body(&mut body, &mut paints, edits, &state.fields);
    Ok(Some((body, paints)))
}

/// The height, in px, a shape `width` px wide that resizes to its text (`spAutoFit`) takes
/// with `edits` made in its words, as the build writes it once they are built; `None` for a
/// shape that does not resize to its text, or a renderer without fonts.
pub(crate) fn composed_height<'a>(
    r: &Renderer<'a>,
    inheritance: &dyn Inheritance<'a>,
    shape: &ElementView<'a>,
    width: f64,
    edits: &[Composed<'_>],
) -> Result<Option<f64>, RenderError> {
    let Some(state) = r.text.as_ref() else {
        return Ok(None);
    };
    let Some((body, _)) = composed_shape_body(state, inheritance, shape, edits)? else {
        return Ok(None);
    };
    if body.body_properties.auto_fit != AutoFit::SpAutofit {
        return Ok(None);
    }
    let leaf = TextLeaf::of_applied(&inheritance.shape(shape)?, &body);
    let theme = inheritance.theme();
    let height = measuring(state, &theme, |ctx| leaf.fitted_height(ctx, emu_of(width)));
    Ok(Some(height as f64 / crate::units::EMU_PER_PX))
}

/// The settings a body that shrinks to its text (`normAutofit`) is drawn at in a box `width`
/// by `height` px with `edits` made in its words: the `fontScale` and `lnSpcReduction` the
/// build stores once they are built, reckoned from `body`, the words with the edits made.
fn refitted_settings<'a>(
    state: &TextState<'_>,
    inheritance: &dyn Inheritance<'a>,
    shape: &ElementView<'a>,
    body: &TextBody,
    (width, height): (f64, f64),
) -> Result<NormalFit, RenderError> {
    let leaf = TextLeaf::of_applied(&inheritance.shape(shape)?, body);
    Ok(measuring(state, &inheritance.theme(), |ctx| {
        leaf.fitted_settings(ctx, emu_of(width), emu_of(height))
    }))
}

/// A length in px as the whole EMU a frame states it in.
fn emu_of(px: f64) -> f64 {
    (px * crate::units::EMU_PER_PX).round()
}

/// `body` with every field run printing what its field prints on this
/// page; a field this renderer does not print keeps the text the file
/// stores in it.
fn print_fields(body: &mut TextBody, fields: &FieldContext) {
    for run in body.paragraphs.iter_mut().flat_map(|p| p.runs.iter_mut()) {
        if let Some(field) = &run.field_type
            && let Some(text) = format_field(field, run.properties.lang.as_deref(), fields)
        {
            run.text = text;
        }
    }
}

/// The text of a shape drawn in its own box; empty for a shape with no text.
#[derive(Default)]
pub(crate) struct ShapeText {
    pub items: Vec<Item>,
    /// Its geometry when recorded, with the map from the body's frame into the shape's group.
    pub geometry: Option<(Affine, BodyGeometry)>,
    /// The frame its warp is evaluated in, when it states one.
    pub warp: Option<WarpFrame>,
    /// [`DrawnText::reach`] in the shape's group.
    pub reach: Option<Rect>,
}

/// The text of `shape` drawn in its own box `frame` (the shape's group's
/// space), with its geometry's text rectangle; empty for a shape with no
/// text.
pub(crate) fn shape_text<'a>(
    r: &mut Renderer<'a>,
    (part, key): (&Part<'a>, &str),
    place: &Place<'a>,
    shape: &ElementView<'a>,
    (frame, geometry): (&Frame, &Geometry),
    notes: &mut Notes,
) -> Result<ShapeText, RenderError> {
    let inheritance = part.inheritance();
    let stated = match shape.text {
        ElementText::Drawing(body) => Some(body),
        ElementText::None => None,
    };
    // A body with no text draws nothing, yet takes a caret where its
    // geometry is recorded.
    let takes_caret = r.records_text && stated.is_some();
    let composing = r.composing_of(key, None);
    if !(has_text(stated) || takes_caret || composing.is_some()) {
        return Ok(ShapeText::default());
    }
    let Some(state) = r.text.as_ref() else {
        notes.push(TEXT_WITHOUT_FONTS);
        return Ok(ShapeText::default());
    };
    let words = match composing {
        Some(edits) => {
            let refit = r.refitting(key).is_some();
            match composed_shape_body(state, &*inheritance, shape, edits)? {
                Some((mut body, paints)) => {
                    if refit && body.body_properties.auto_fit == AutoFit::NormAutofit {
                        let fit = refitted_settings(
                            state,
                            &*inheritance,
                            shape,
                            &body,
                            (frame.w, frame.h),
                        )?;
                        body.body_properties.font_scale = fit.scale();
                        body.body_properties.ln_spc_reduction = fit.reduction();
                    }
                    Some((body, paints))
                }
                None => None,
            }
        }
        None => inheritance
            .text_body(shape)?
            .map(|body| Ok::<_, RenderError>((body, inheritance.text_paint(shape)?)))
            .transpose()?
            .map(|(body, paints)| (body, paints.unwrap_or_default())),
    };
    let Some((mut body, mut paints)) = words else {
        return Ok(ShapeText::default());
    };
    let style = r.style_of(key);
    if let Some(style) = style {
        style.text_format(&mut body, &mut paints);
    }
    body.body_properties.face_lines = r.in_diagram;
    let room = words_room(geometry, frame, &mut body.body_properties);
    // The words are set in the box as it stands unmirrored, whichever way the shape is.
    let to_room = frame.flip().then(Affine::translate(room.x, room.y));
    let ranges = r.text_ranges.then_some(key);
    let drawn = body_items(
        r,
        &inheritance.theme(),
        BodyInput {
            body,
            paints: &paints,
            frame: ShapeBox {
                width: room.width,
                height: room.height,
                rotation: frame.rotation,
                flip_v: frame.flip_v,
            },
            place,
            box_to_page: place.to_page.then(frame.affine()).then(to_room),
            rels: part.rels,
            is_table_cell: false,
            ranges,
            recolour: style.and_then(|s| s.text),
        },
        notes,
    )?;
    let Some(drawn) = drawn else {
        return Ok(ShapeText::default());
    };
    // A flipped shape mirrors its geometry and not its words: the words are
    // flipped back inside the shape's group, then turned as the body's
    // frame says.
    let transform = to_room.then(drawn.to_shape);
    let geometry = drawn.geometry.map(|g| (transform, g));
    let warp = drawn.warp.map(|w| WarpFrame {
        to_box: transform,
        ..w
    });
    let items = drawn.item.map_or_else(Vec::new, |item| {
        let mut placed = Group::new(vec![item]);
        placed.transform = transform;
        vec![Item::Group(placed)]
    });
    Ok(ShapeText {
        items,
        geometry,
        warp,
        reach: drawn.reach.map(|reach| transform.covering(reach)),
    })
}

/// The box the words of a shape at `frame` are laid out in, `bp` theirs, in the shape's box as it
/// stands on the page before its turn.
///
/// It is the text rectangle of `geometry`, mirrored with the outline: PowerPoint 16.114 set the words
/// of a right triangle, a callout, a rectangle with a corner cut and a custom geometry in the
/// mirrored rectangle for `flipH`, `flipV` and both, the insets by the words' own sides, and turned a
/// body stating `@rot` or `@upright` about the middle of that rectangle
/// (`testing/powerpoint-probes/mirrored-text`). A warp is laid over the whole box, inside which the
/// rectangle insets its words.
fn words_room(geometry: &Geometry, frame: &Frame, bp: &mut BodyProperties) -> Rect {
    let (left, top, right, foot) = geometry.text_insets(frame.w, frame.h);
    if bp.prst_tx_warp.is_none() {
        return Rect::new(
            if frame.flip_h { right } else { left },
            if frame.flip_v { foot } else { top },
            (frame.w - left - right).max(0.0),
            (frame.h - top - foot).max(0.0),
        );
    }
    // Half a turn for `flipV` leaves one mirroring across, or none.
    let (left, right) = match frame.flip_h == frame.flip_v {
        true => (left, right),
        false => (right, left),
    };
    let inset = |margin: Emu, px: f64| {
        let more = (px * crate::units::EMU_PER_PX).round() as i64;
        Emu(margin.0.saturating_add(more))
    };
    bp.margin_left = inset(bp.margin_left, left);
    bp.margin_top = inset(bp.margin_top, top);
    bp.margin_right = inset(bp.margin_right, right);
    bp.margin_bottom = inset(bp.margin_bottom, foot);
    Rect::new(0.0, 0.0, frame.w, frame.h)
}

/// The words of `body`, a shape's text body read against `theme`, laid out in a box `width` by
/// `height` px at the sizes they state, nothing painted: where they stand, for a caller that
/// needs the room they take. `None` for a renderer without fonts and a body running
/// vertically (whose lines are turned).
pub fn laid_out<'a>(
    r: &Renderer<'a>,
    mut body: TextBody,
    theme: &Theme<'a>,
    (width, height): (f64, f64),
) -> Option<DrawnBody> {
    let state = r.text.as_ref()?;
    print_fields(&mut body, &state.fields);
    let mut words = r.words;
    budget::cut(&mut body, false, &mut words);
    let body_frame = BodyFrame::of(
        &body.body_properties,
        ShapeBox {
            width,
            height,
            rotation: 0.0,
            flip_v: false,
        },
        (1.0, 1.0),
        1.0,
    );
    let script = script_fonts(theme);
    let measurer = state.measurer(&script, grid_of(&body.body_properties));
    let request = DrawRequest {
        body: &body,
        width: body_frame.width,
        height: body_frame.height,
        correction: body_frame.correction,
        is_table_cell: false,
        kinsoku: &state.kinsoku,
        equations: Some(&state.equations),
        highlighted: &|_, _| false,
    };
    let drawn = draw_body(&request, &measurer);
    (drawn.turn == Affine::IDENTITY).then_some(drawn)
}

/// A text body to draw in a box, and what it is painted with.
pub struct BodyInput<'b, 'a> {
    /// The body, its insets and anchor included; its field runs are printed
    /// here.
    pub body: TextBody,
    pub paints: &'b [ParagraphPaint<'a>],
    /// The box the body is laid out in, in its element's space.
    pub frame: ShapeBox,
    /// Where the element is drawn, whose scale the words are set at.
    pub place: &'b Place<'b>,
    /// The map from the box's space to page pixels, where the words stand
    /// unmoved by an effect: what a pattern fill's cells are laid against.
    pub box_to_page: Affine,
    /// The relationships of the part the body is stated in, which a picture
    /// fill's bytes are found through.
    pub rels: &'b [Relationship],
    /// A table cell's words take half the extra leading of their first line.
    pub is_table_cell: bool,
    /// The key of the shape whose paragraphs are each drawn in a group keyed
    /// [`paragraph_key`]; `None` draws the words in one group.
    ///
    /// [`paragraph_key`]: crate::paragraph_key
    pub ranges: Option<&'b str>,
    /// The colour each part of the words is drawn in, made of the one it states
    /// ([`crate::ElementStyle::text`]); `None` draws the stated colours.
    pub recolour: Option<&'b dyn Fn(TextAt, ResolvedColor) -> ResolvedColor>,
}

/// Where a body's characters stand in its frame and what its paragraphs'
/// breaks need, when the renderer records them
/// ([`Renderer::records_text`]).
pub struct BodyGeometry {
    pub boxes: Vec<CharBox>,
    pub item_breaks: Vec<ItemBreakFinding>,
    /// Where its places are, which the editing operations answer from.
    pub edit: EditBody,
}

/// A body drawn: its item, the map from its frame to the box, and its
/// geometry when recorded.
pub struct DrawnText {
    /// What it draws; `None` for a body drawing nothing whose geometry is
    /// recorded, where a caret still stands.
    pub item: Option<Item>,
    pub to_shape: Affine,
    pub geometry: Option<BodyGeometry>,
    /// The frame the body's warp is evaluated in, mapped by `to_shape`; `None`
    /// for a body stating no warp, or one the standard does not define.
    pub warp: Option<WarpFrame>,
    /// What the lines of the words cover, mapped by `to_shape` ([`line_reach`]); `None` for a body
    /// without a line that draws something.
    pub reach: Option<Rect>,
}

/// How far the box of a line of words reaches past its ends, over the line and under it, in ems of
/// its largest size. PowerPoint 16.114 laid the fade of a reflection from 0.3 em over the first
/// line to 0.6 em under the last, and drew its picture from 0.6 em before the words: 14, 20, 30, 40
/// and 60 pt Arial, Calibri, Times New Roman and Malgun Gothic at the top, the middle and the
/// bottom of their boxes, one line, two and three (`testing/powerpoint-probes/reflections`).
const REACH_BESIDE_EM: f64 = 0.6;
const REACH_OVER_EM: f64 = 0.3;
const REACH_UNDER_EM: f64 = 0.6;

/// The box of `line`'s words: the line itself, one single spacing high, and what lies past it.
fn line_reach(line: &DrawnLine) -> Rect {
    let em = line.size_pt * PX_PER_PT;
    let (left, right) = line.words;
    let over = line.ascender_ratio + REACH_OVER_EM;
    let height = REACH_OVER_EM + SINGLE_LINE_PITCH_EM + REACH_UNDER_EM;
    Rect::new(
        left - REACH_BESIDE_EM * em,
        line.baseline - over * em,
        right - left + 2.0 * REACH_BESIDE_EM * em,
        height * em,
    )
}

/// `input`'s words laid out by `typeslides-text` and painted, with the map
/// from the body's frame to the box; `None` when they draw nothing. The
/// caller has checked that text is drawn ([`Renderer::text`] is set).
pub fn body_items<'p>(
    r: &mut Renderer<'_>,
    theme: &Theme<'p>,
    input: BodyInput<'_, 'p>,
    notes: &mut Notes,
) -> Result<Option<DrawnText>, RenderError> {
    let Some(state) = r.text.as_ref() else {
        notes.push(TEXT_WITHOUT_FONTS);
        return Ok(None);
    };
    let mut body = input.body;
    print_fields(&mut body, &state.fields);
    let apart =
        body.body_properties.prst_tx_warp.is_some() || (r.text_units && input.ranges.is_some());
    if budget::cut(&mut body, apart, &mut r.words) {
        notes.push(budget::TEXT_PAST_PAGE);
    }
    let body_frame = BodyFrame::of(
        &body.body_properties,
        input.frame,
        input.place.to_page.axis_scales(),
        input.place.stroke_scale,
    );
    let script = script_fonts(theme);
    let measurer = state.measurer(&script, grid_of(&body.body_properties));
    let paints = input.paints;
    let highlighted = |paragraph: usize, run: usize| {
        paints
            .get(paragraph)
            .and_then(|p| p.runs.get(run))
            .is_some_and(|paint| paint.highlight.is_some())
    };
    let request = DrawRequest {
        body: &body,
        width: body_frame.width,
        height: body_frame.height,
        correction: body_frame.correction,
        is_table_cell: input.is_table_cell,
        kinsoku: &state.kinsoku,
        equations: Some(&state.equations),
        highlighted: &highlighted,
    };
    let drawn = draw_body(&request, &measurer);
    let warp = warp_frame(&body, &body_frame);
    let geometry = r.records_text.then(|| {
        let boxes = char_boxes(&body, &drawn);
        let edit = EditBody::with_boxes(&body, &drawn, &boxes);
        BodyGeometry {
            edit: match input.is_table_cell {
                true => edit.with_line_ends(line_end_spaces(&request, &measurer)),
                false => edit,
            },
            boxes,
            item_breaks: item_breaks(&request, &measurer),
        }
    });
    notes.extend(drawn.not_drawn.iter().copied());
    let fills = RunFills {
        paints: Some(Paints {
            palette: &r.palette,
            rels: input.rels,
            resources: r.resources,
            linked: r.linked,
            pictures: &r.pictures,
        }),
        to_page: Some(input.box_to_page.then(body_frame.to_shape).then(drawn.turn)),
    };
    let links = RunLinks {
        targets: r.links,
        rels: input.rels,
    };
    let items = match &drawn.warp {
        Some(warped) => {
            warp::warp_items(warped, paints, (&fills, Some(&links), &mut r.list), notes)?
        }
        None => {
            let text_units = r.text_units;
            let mut painter = Painter {
                list: &mut r.list,
                faces: &mut r.faces,
                paints,
                measurer: &measurer,
                block_top: drawn.block_top,
                notes,
                equations: &state.equations,
                equation_font: OnceCell::new(),
                fills,
                links: Some(links),
                recolour: input.recolour,
                at: TextAt::default(),
                text_layer: !body.body_properties.force_aa,
            };
            match input.ranges {
                None => {
                    let mut items = Vec::new();
                    for line in &drawn.lines {
                        painter.at = TextAt {
                            paragraph: line.paragraph,
                            ..TextAt::default()
                        };
                        items.extend(painter.line(line)?);
                    }
                    items
                }
                Some(key) => {
                    let units = text_units.then(|| Units::of(&body, &drawn));
                    let (items, boxes) =
                        paragraph_groups(&mut painter, &drawn.lines, key, units.as_ref())?;
                    let to_page = input.box_to_page.then(body_frame.to_shape).then(drawn.turn);
                    r.range_boxes
                        .extend(boxes.into_iter().map(|b| TextRangeBox {
                            shape: key.to_owned(),
                            paragraph: b.paragraph,
                            key: b.key,
                            frame: b.frame,
                            to_page,
                            unit: b.unit,
                        }));
                    items
                }
            }
        }
    };
    if items.is_empty() {
        return Ok(geometry.map(|geometry| DrawnText {
            item: None,
            to_shape: body_frame.to_shape,
            geometry: Some(geometry),
            warp,
            reach: None,
        }));
    }
    let reach = drawn
        .lines
        .iter()
        .map(line_reach)
        .reduce(Rect::union)
        .map(|reach| drawn.turn.covering(reach));
    let mut turned = Group::new(items);
    turned.transform = drawn.turn;
    let inner = match drawn.clip_width {
        Some(width) => {
            let mut clipped = Group::new(vec![Item::Group(turned)]);
            clipped.clip = Some(Clip {
                path: Path::rect(Rect::new(0.0, -CLIP_REACH, width, 2.0 * CLIP_REACH))?,
                rule: FillRule::NonZero,
                edges: EdgeMode::Smooth,
            });
            clipped
        }
        None => turned,
    };
    Ok(Some(DrawnText {
        item: Some(Item::Group(inner)),
        to_shape: body_frame.to_shape,
        geometry,
        warp,
        reach,
    }))
}

/// A paragraph, or a word or a letter of it, drawn in a group of its own, and its box
/// ([`TextRangeBox::frame`]).
struct GroupBox {
    paragraph: usize,
    key: String,
    frame: Rect,
    unit: Option<TextUnitPlace>,
}

/// How far above its first baseline and below its last a paragraph's box reaches, in ems of its
/// lines' largest size. PowerPoint 16.114 moved, turned and stretched a one-line paragraph of
/// 54 pt Calibri about a point 0.2 em above its baseline, and a fly-in from the bottom started
/// with the box's top at the page's bottom edge 1.3 em above the baseline, whether the body held
/// one, two or four paragraphs (`testing/vrt/cases/playback-builds`: zoom, half spin, grow, fly-in).
const PARAGRAPH_ABOVE_EM: f64 = 1.3;
const PARAGRAPH_BELOW_EM: f64 = 0.9;

/// Each paragraph's words and letters ([`typecore_text::units`]), and the paragraph offset of
/// every character each drawn piece shows: what a body's glyphs are grouped by when
/// [`Renderer::text_units`] asks.
///
/// [`Renderer::text_units`]: crate::renderer::Renderer::text_units
struct Units {
    /// By paragraph: the unit each character of the paragraph is in, words and letters; `None`
    /// for a character in none (white space is no letter).
    words: Vec<Vec<Option<usize>>>,
    letters: Vec<Vec<Option<usize>>>,
    /// By line, piece and drawn character.
    offsets: Vec<Vec<Vec<Option<usize>>>>,
}

impl Units {
    fn of(body: &TextBody, drawn: &typecore_text::drawn::DrawnBody) -> Self {
        let index = |unit: TextUnit| {
            body.paragraphs
                .iter()
                .map(|p| {
                    let mut of_char = Vec::new();
                    for (k, range) in paragraph_units(p, unit).into_iter().enumerate() {
                        of_char.resize(range.start, None);
                        of_char.resize(range.end, Some(k));
                    }
                    of_char
                })
                .collect()
        };
        Self {
            words: index(TextUnit::Word),
            letters: index(TextUnit::Letter),
            offsets: drawn_offsets(body, drawn),
        }
    }

    /// The word character `offset` of `paragraph` is in, and its letter (`None` for white
    /// space).
    fn of_char(&self, paragraph: usize, offset: usize) -> Option<(usize, Option<usize>)> {
        let word = (*self.words.get(paragraph)?.get(offset)?)?;
        let letter = self
            .letters
            .get(paragraph)
            .and_then(|l| l.get(offset).copied())
            .flatten();
        Some((word, letter))
    }
}

/// `lines` painted, the lines of each paragraph in a group keyed [`paragraph_key`] of `key`,
/// the groups in the order their paragraphs' first lines are drawn; and each paragraph with its
/// box ([`TextRangeBox::frame`]): across its lines' words, from [`PARAGRAPH_ABOVE_EM`] above
/// its first baseline to [`PARAGRAPH_BELOW_EM`] below its last. With `units`, each word of a
/// line is drawn in a group of its own inside its paragraph's ([`word_key`]) and each letter in
/// one inside its word's ([`letter_key`]), each with its box: across its glyphs, the strip its
/// line takes down.
///
fn paragraph_groups(
    painter: &mut Painter<'_, '_>,
    lines: &[DrawnLine],
    key: &str,
    units: Option<&Units>,
) -> Result<(Vec<Item>, Vec<GroupBox>), RenderError> {
    let mut paragraphs: Vec<(usize, Vec<Item>, Rect)> = Vec::new();
    let mut unit_boxes = Vec::new();
    // How many parts of each word have been drawn, by paragraph and word: a word a line wraps
    // inside goes on in a part of its own on the next line.
    let mut parts: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    for (index, line) in lines.iter().enumerate() {
        let size = line.size_pt * runs::PX_PER_PT;
        let top = line.baseline - PARAGRAPH_ABOVE_EM * size;
        let height = (PARAGRAPH_ABOVE_EM + PARAGRAPH_BELOW_EM) * size;
        painter.at = TextAt {
            paragraph: line.paragraph,
            ..TextAt::default()
        };
        let items = match units.and_then(|u| u.offsets.get(index).map(|o| (u, o))) {
            None => painter.line(line)?,
            Some((units, offsets)) => {
                let mut items = Vec::new();
                if let Some(bullet) = &line.bullet {
                    items.extend(painter.bullet(line, bullet)?);
                }
                let mut words: Vec<UnitGroup> = Vec::new();
                for (piece, offsets) in line.pieces.iter().zip(offsets) {
                    for (range, at) in unit_spans(piece, offsets, units, line.paragraph) {
                        let Some((word, letter)) = at else {
                            painter.at.word = None;
                            painter.at.letter = None;
                            items.extend(painter.piece(line, &sub_piece(piece, range))?);
                            continue;
                        };
                        let sub = sub_piece(piece, range);
                        painter.at.word = Some(word);
                        painter.at.letter = letter;
                        let drawn = painter.piece(line, &sub)?;
                        let extent = glyph_extent(&sub.glyphs);
                        let w = match words.last_mut() {
                            Some(w) if w.index == word => w,
                            _ => {
                                words.push(UnitGroup::new(word));
                                let Some(w) = words.last_mut() else {
                                    continue;
                                };
                                w
                            }
                        };
                        // White space is in its word, in no letter, and outside the word's box,
                        // as the spaces a line ends in are outside a paragraph's.
                        let Some(letter) = letter else {
                            w.items.extend(drawn);
                            continue;
                        };
                        w.extend(extent);
                        match w.letters.last_mut() {
                            Some(l) if l.index == letter => {
                                l.extend(extent);
                                l.items.extend(drawn);
                            }
                            _ => {
                                let mut l = UnitGroup::new(letter);
                                l.extend(extent);
                                l.items = drawn;
                                w.letters.push(l);
                            }
                        }
                    }
                }
                for w in words {
                    let part = parts.entry((line.paragraph, w.index)).or_insert(0);
                    let word_group = word_key(key, line.paragraph, w.index, *part);
                    let word_frame = w.frame(top, height);
                    let mut letters = Vec::with_capacity(w.letters.len());
                    for l in w.letters {
                        let letter_group = letter_key(key, line.paragraph, l.index);
                        unit_boxes.push(GroupBox {
                            paragraph: line.paragraph,
                            key: letter_group.clone(),
                            frame: l.frame(top, height),
                            unit: Some(TextUnitPlace {
                                unit: TextUnit::Letter,
                                index: l.index,
                                part: 0,
                            }),
                        });
                        let mut g = Group::new(l.items);
                        g.key = Some(NodeKey::new(letter_group)?);
                        letters.push(Item::Group(g));
                    }
                    unit_boxes.push(GroupBox {
                        paragraph: line.paragraph,
                        key: word_group.clone(),
                        frame: word_frame,
                        unit: Some(TextUnitPlace {
                            unit: TextUnit::Word,
                            index: w.index,
                            part: *part,
                        }),
                    });
                    *part += 1;
                    letters.extend(w.items);
                    let mut g = Group::new(letters);
                    g.key = Some(NodeKey::new(word_group)?);
                    items.push(Item::Group(g));
                }
                items
            }
        };
        let (left, right) = line.words;
        let strip = Rect::new(left, top, right - left, height);
        match paragraphs.iter_mut().find(|(p, _, _)| *p == line.paragraph) {
            Some((_, drawn, frame)) => {
                drawn.extend(items);
                *frame = frame.union(strip);
            }
            None => paragraphs.push((line.paragraph, items, strip)),
        }
    }
    let mut items = Vec::with_capacity(paragraphs.len());
    let mut boxes = Vec::with_capacity(paragraphs.len() + unit_boxes.len());
    for (paragraph, drawn, frame) in paragraphs {
        let mut group = Group::new(drawn);
        group.key = Some(NodeKey::new(paragraph_key(key, paragraph))?);
        items.push(Item::Group(group));
        boxes.push(GroupBox {
            paragraph,
            key: paragraph_key(key, paragraph),
            frame,
            unit: None,
        });
    }
    boxes.extend(unit_boxes);
    Ok((items, boxes))
}

/// A word or a letter being gathered on one line: its place among its paragraph's units, its
/// glyphs' extent across and what draws it.
struct UnitGroup {
    index: usize,
    across: Option<(f64, f64)>,
    items: Vec<Item>,
    letters: Vec<UnitGroup>,
}

impl UnitGroup {
    fn new(index: usize) -> Self {
        Self {
            index,
            across: None,
            items: Vec::new(),
            letters: Vec::new(),
        }
    }

    fn extend(&mut self, extent: Option<(f64, f64)>) {
        if let Some((l, r)) = extent {
            self.across = Some(self.across.map_or((l, r), |(a, b)| (a.min(l), b.max(r))));
        }
    }

    /// The box: across the glyphs, the line's strip down; an empty box at the strip's left for
    /// a unit with no glyph.
    fn frame(&self, top: f64, height: f64) -> Rect {
        let (left, right) = self.across.unwrap_or((0.0, 0.0));
        Rect::new(left, top, right - left, height)
    }
}

/// A run of a piece's drawn characters and the word and the letter they show, `None` for
/// characters showing none of the paragraph's.
type UnitSpan = (Range<usize>, Option<(usize, Option<usize>)>);

/// The runs of `piece`'s drawn characters that show one letter each (and so one word), in the
/// piece's order, with that word and letter; a run whose characters show none of the
/// paragraph's (`offsets` `None`) has none.
fn unit_spans(
    piece: &DrawnPiece,
    offsets: &[Option<usize>],
    units: &Units,
    paragraph: usize,
) -> Vec<UnitSpan> {
    let count = piece.text.chars().count();
    let mut out: Vec<UnitSpan> = Vec::new();
    for i in 0..count {
        let at = offsets
            .get(i)
            .copied()
            .flatten()
            .and_then(|o| units.of_char(paragraph, o));
        match out.last_mut() {
            Some((range, last)) if *last == at => range.end = i + 1,
            _ => out.push((i..i + 1, at)),
        }
    }
    out
}

/// The part of `piece` drawing its characters `range` (of its drawn text): their glyphs, and the
/// line as far as the letter after them, or as the piece reaches behind its last, so what the
/// letters stand on (a highlight, an underline) runs on across the spacing of the run and the
/// room of a line spread over its column.
fn sub_piece(piece: &DrawnPiece, range: Range<usize>) -> DrawnPiece {
    let text: String = piece
        .text
        .chars()
        .skip(range.start)
        .take(range.len())
        .collect();
    let (own, others): (Vec<_>, Vec<_>) = piece
        .glyphs
        .iter()
        .partition(|g| range.contains(&g.cluster));
    let glyphs: Vec<_> = own
        .into_iter()
        .map(|g| DrawnGlyph {
            cluster: g.cluster - range.start,
            ..g.clone()
        })
        .collect();
    let (x, width) = match glyph_extent(&glyphs) {
        Some((left, right)) => {
            let from = match others.iter().any(|g| g.x < left) {
                true => left,
                false => left.min(piece.x),
            };
            let to = others
                .iter()
                .map(|g| g.x)
                .filter(|&x| x > left)
                .fold(piece.x + piece.width, f64::min);
            (from, right.max(to) - from)
        }
        None => (piece.x, 0.0),
    };
    DrawnPiece {
        text,
        glyphs,
        x,
        width,
        ..piece.clone()
    }
}

/// How far across `glyphs` reach; `None` for none.
fn glyph_extent(glyphs: &[DrawnGlyph]) -> Option<(f64, f64)> {
    glyphs
        .iter()
        .map(|g| (g.x, g.x + g.advance))
        .reduce(|(a, b), (l, r)| (a.min(l), b.max(r)))
}

/// The frame `body`'s warp is evaluated in: the body's frame, at the size the
/// warp bends the words in ([`typecore_text::drawn`]), mapped into the box
/// by the frame's own map; `None` for a body stating no warp or a preset the
/// standard does not define.
fn warp_frame(body: &TextBody, frame: &BodyFrame) -> Option<WarpFrame> {
    let text_warp = body.body_properties.prst_tx_warp.as_ref()?;
    Some(WarpFrame {
        definition: warp_definition(&text_warp.preset)?,
        adjust: text_warp.adjust_values.clone(),
        width: frame.width,
        height: frame.height,
        to_box: frame.to_shape,
    })
}

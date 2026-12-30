//! How much room a text body takes, and where its lines land in that room.
//!
//! A text box, a list item and a table cell are measured by
//! [`crate::place_paragraphs`], the same call the renderer draws with, so the
//! box a layout reserves is the box the words land in. The layout crate asks through
//! [`MeasureContext::measure_text`] from its leaves; nothing here knows the layout
//! engine's types.
//!
//! **The column is the frame's width, and the frame is EMU.** A layout writes every
//! frame as whole EMU, rounded to the nearest (`docs/design/model.md`, units), and the
//! renderer wraps a paragraph at that width less the insets and the paragraph's margins,
//! on PowerPoint's advance grid (`crate::text_wrap`). So a definite width is
//! measured at exactly that width, and a natural width is the narrowest column holding
//! every line on the grid ([`crate::text_wrap::column_holding`]) with
//! [`FRAME_ROUNDING_PX`] over it for the rounding; words that never wrap (`wrap="none"`)
//! need only their own width.

mod flow;
mod key;
mod stacked;

pub use flow::{Insets, TextFlow};

use crate::math_measurer::{holds_equations, limit_displayed_equations};
use crate::text_wrap::{DEFAULT_FONT_SIZE, column_holding};
use crate::{BlockAnchor, BlockBox, PlacedLine, paragraph_rooms, place_paragraphs};
use typecore_font::caps::resolve_caps_in;
use typecore_font::text_model::{AutoFit, Paragraph, TextBody, VerticalAnchor, WrapMode};
use typecore_font::{ColumnMeasurer, Kinsoku, MemoisingMeasurer, TextMeasurer};
use typecore_units::Pt;
use typecore_units::lru::BytesLru;

use key::{MeasureKey, block_bytes, has_caps, key};

/// The bytes of measured blocks one context keeps, letting go of the least recently
/// read first.
///
/// Opening SlideGlance 1's 288-slide proposal deck measured 37,266 blocks (28 MiB at
/// about 750 bytes each); an edit then read back the 83 blocks of the slide it changed.
/// 8 MiB keeps about 11,000 blocks, the slides edited last among them, so an edit loop
/// answers every block from memory while the blocks of slides nobody has touched since
/// the open go.
pub const MEASURE_CACHE_BYTES: usize = 8 << 20;

/// EMU in a pixel at 96 pixels to the inch.
const EMU_PER_PX: f64 = 9525.0;

/// What a natural width carries over the narrowest column holding its lines: one EMU.
/// The frame is rounded to the nearest EMU, which can take up to half of one off, and a
/// grid-exact column a fraction under its grid step wraps its widest line; the line room
/// tolerates only float noise.
pub const FRAME_ROUNDING_PX: f64 = 1.0 / EMU_PER_PX;

/// The room a leaf is being laid out at, in px. `None` on an axis is a probe for the
/// natural size: the layout engine's max-content and min-content queries both arrive as
/// no column at all.
///
/// **An empty width is not turned into a probe here**, because a text box and a list
/// disagree about it. A text box probed at zero reports its natural size; a list probed
/// at zero wraps every token onto its own line. A node that wants the text box's rule
/// calls [`MeasureConstraint::without_empty_width`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MeasureConstraint {
    /// The content width, padding and border already taken off.
    pub width: Option<f64>,
    /// The content height.
    pub height: Option<f64>,
}

impl MeasureConstraint {
    /// The same constraint with an empty width read as a probe. A layout probing a text
    /// box at width zero would otherwise force every whitespace token onto its own line
    /// and keep a tall, narrow intrinsic size the constrained pass never overwrites.
    #[must_use]
    pub fn without_empty_width(self) -> Self {
        Self {
            width: self.width.filter(|width| *width > 0.0),
            height: self.height,
        }
    }
}

/// Words to be measured, with everything `place_paragraphs` reads.
#[derive(Clone, Debug, PartialEq)]
// Each flag is an independent switch the measurement reads by name.
#[allow(clippy::struct_excessive_bools)]
pub struct TextRequest {
    pub paragraphs: Vec<Paragraph>,
    /// The size a run that names none is drawn at.
    pub default_font_size: Pt,
    /// Whether a line that runs past the column breaks. `wrap="none"` and an
    /// unconstrained probe both leave it false, and then every paragraph is one line at
    /// its natural width.
    pub wrap: bool,
    /// `a:normAutofit@lnSpcReduction`, as a fraction.
    pub ln_spc_reduction: f64,
    /// `a:normAutofit@fontScale`, as a factor.
    pub font_scale: f64,
    /// `a:bodyPr@compatLnSpc`.
    pub compat_ln_spc: bool,
    pub insets: Insets,
    pub anchor: BlockAnchor,
    /// Whether the words are a table cell's, whose row is as high as they reach: to the
    /// last line's single descent, however its spacing cuts its box
    /// (`testing/powerpoint-probes/cell-spacing`).
    pub is_table_cell: bool,
    /// `a:bodyPr@spcFirstLastPara`: a block held at the middle or the foot counts the
    /// first paragraph's space before and the last's space after in its height.
    pub spc_first_last_para: bool,
    /// Every line is set by its face's own line (`BodyProperties::face_lines`): the
    /// node text of a diagram's drawing.
    pub face_lines: bool,
    /// How the words run in the box (`a:bodyPr@vert`).
    pub flow: TextFlow,
}

impl TextRequest {
    /// A request for `paragraphs` at `default_font_size`, everything else at what a
    /// plain text box states: wrapping, no autofit reduction, no insets, held at the
    /// top.
    #[must_use]
    pub fn new(paragraphs: Vec<Paragraph>, default_font_size: Pt) -> Self {
        Self {
            paragraphs,
            default_font_size,
            wrap: true,
            ln_spc_reduction: 0.0,
            font_scale: 1.0,
            compat_ln_spc: false,
            insets: Insets::default(),
            anchor: BlockAnchor::Top,
            is_table_cell: false,
            spc_first_last_para: false,
            face_lines: false,
            flow: TextFlow::Across,
        }
    }

    /// A request for a text body as its `a:bodyPr` states it: its insets, wrapping,
    /// autofit scales, line spacing rule, anchor and direction.
    #[must_use]
    pub fn of_body(body: &TextBody) -> Self {
        let bp = &body.body_properties;
        let (font_scale, ln_spc_reduction) = match bp.auto_fit {
            AutoFit::NormAutofit => (bp.font_scale, bp.ln_spc_reduction),
            AutoFit::NoAutofit | AutoFit::SpAutofit => (1.0, 0.0),
        };
        Self {
            default_font_size: Pt::new(DEFAULT_FONT_SIZE),
            paragraphs: body.paragraphs.clone(),
            wrap: bp.wrap == WrapMode::Square,
            ln_spc_reduction,
            font_scale,
            compat_ln_spc: bp.compat_ln_spc,
            insets: Insets::of_body(bp),
            anchor: match bp.anchor {
                VerticalAnchor::T => BlockAnchor::Top,
                VerticalAnchor::Ctr => BlockAnchor::Centre,
                VerticalAnchor::B => BlockAnchor::Bottom,
            },
            is_table_cell: false,
            spc_first_last_para: bp.spc_first_last_para,
            face_lines: bp.face_lines,
            flow: TextFlow::of(bp.vert),
        }
    }

    /// Sets each run, a line break aside, at the size `size` gives for the one it has, in points:
    /// the request of the body whose runs state those sizes.
    pub fn resize_runs(&mut self, size: &dyn Fn(f64) -> f64) {
        let runs = self.paragraphs.iter_mut().flat_map(|p| &mut p.runs);
        for run in runs.filter(|run| run.text != "\n") {
            let own = run.properties.font_size.unwrap_or(self.default_font_size);
            run.properties.font_size = Some(Pt::new(size(own.0)));
        }
        self.default_font_size = Pt::new(size(self.default_font_size.0));
    }
}

/// A block of words placed in its box.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedBlock {
    /// The narrowest width in px at which every line stays whole: each line's own
    /// width (on the advance grid, rounded up, for words that may wrap), with the room
    /// its paragraph's margins, indent and bullet take beside it.
    pub width: f64,
    /// The room every line takes together, in px: the sum over the lines of the gap
    /// before each and its own height, and for a table's cell the last line's
    /// [`BlockLine::foot`](crate::BlockLine::foot).
    pub height: f64,
    pub lines: Vec<PlacedLine>,
}

/// The box a leaf takes, with the lines it was sized by.
#[derive(Clone, Debug, PartialEq)]
pub struct MeasuredBox {
    pub width: f64,
    pub height: f64,
    /// The lines a text box was sized by; empty for every other leaf.
    pub lines: Vec<PlacedLine>,
}

/// The fonts and line-breaking rules a deck is measured with, and what has been
/// measured so far. One context serves one deck.
///
/// Memory: the measured blocks are bounded by [`MEASURE_CACHE_BYTES`] and released with
/// the context; runs measured once are kept by [`MemoisingMeasurer`] under its own
/// bound.
pub struct MeasureContext<'a> {
    fonts: Box<dyn TextMeasurer + 'a>,
    kinsoku: Kinsoku,
    cache: BytesLru<MeasureKey, PlacedBlock>,
    /// Blocks laid out, and blocks answered from `cache`.
    laid_out: usize,
    reused: usize,
}

impl<'a> MeasureContext<'a> {
    /// A context measuring with `fonts` under the deck's line-breaking rules. The
    /// measurer may borrow (a `PairedTextMeasurer` borrows the resolver and the theme's
    /// script faces it is paired to).
    #[must_use]
    pub fn new(fonts: Box<dyn TextMeasurer + 'a>, kinsoku: Kinsoku) -> Self {
        Self {
            fonts: Box::new(MemoisingMeasurer::new(fonts)),
            kinsoku,
            cache: BytesLru::new(MEASURE_CACHE_BYTES),
            laid_out: 0,
            reused: 0,
        }
    }

    /// The measurer every measurement goes through.
    #[must_use]
    pub fn fonts(&self) -> &dyn TextMeasurer {
        self.fonts.as_ref()
    }

    /// How many blocks are remembered.
    #[must_use]
    pub fn cached(&self) -> usize {
        self.cache.len()
    }

    /// How many blocks were laid out and how many were answered from memory, over
    /// the context's life: a table measured again lays out only the cells whose words
    /// or widths changed.
    #[must_use]
    pub fn counts(&self) -> (usize, usize) {
        (self.laid_out, self.reused)
    }

    /// The room `request` takes at `constraint`, and where its lines land in that box.
    ///
    /// The width reported is the block's width plus [`FRAME_ROUNDING_PX`]; the height
    /// is the room the lines take together. A turned request is measured with its axes swapped: the
    /// box's height is the column its lines run down, and the box it reports is as wide
    /// as its lines stack and as tall as its longest line.
    pub fn measure_text(
        &mut self,
        request: &TextRequest,
        constraint: MeasureConstraint,
    ) -> MeasuredBox {
        if request.flow == TextFlow::Stacked {
            let block = self.place(request, constraint);
            return MeasuredBox {
                width: block.width,
                height: block.height + FRAME_ROUNDING_PX,
                lines: block.lines,
            };
        }
        if request.flow == TextFlow::Turned {
            let block = self.place(
                request,
                MeasureConstraint {
                    width: constraint.height,
                    height: constraint.width,
                },
            );
            return MeasuredBox {
                width: block.height,
                height: block.width + FRAME_ROUNDING_PX,
                lines: block.lines,
            };
        }
        let block = self.place(request, constraint);
        MeasuredBox {
            width: block.width + FRAME_ROUNDING_PX,
            height: block.height,
            lines: block.lines,
        }
    }

    /// Where `request`'s words, laid out in a box `width` by `height` px, first run
    /// past the box: the paragraph and the character in its text (`BlockLine::start`)
    /// of the first line whose room does not end above the box's bottom inset. `None`
    /// when every line fits, and when the first line itself does not, since a box too
    /// short for one line keeps it rather than sending everything on.
    pub fn first_line_past(
        &mut self,
        request: &TextRequest,
        width: f64,
        height: f64,
    ) -> Option<(usize, usize)> {
        let inset = request.insets;
        // A turned request lays its lines out in the box turned, and a stacked one fills
        // columns in the box as it stands; both stack their lines across the box's width,
        // so they run past it at its right inset.
        let constraint = match request.flow {
            TextFlow::Across => MeasureConstraint {
                width: Some((width - inset.left - inset.right).max(0.0)),
                height: Some(height),
            },
            TextFlow::Turned => MeasureConstraint {
                width: Some((height - inset.top - inset.bottom).max(0.0)),
                height: Some(width),
            },
            TextFlow::Stacked => MeasureConstraint {
                width: Some((width - inset.left - inset.right).max(0.0)),
                height: Some((height - inset.top - inset.bottom).max(0.0)),
            },
        };
        let block = self.place(request, constraint);
        let floor = if request.flow.runs_down() {
            width - inset.right
        } else {
            height - inset.bottom
        };
        let cut = block
            .lines
            .iter()
            .find(|placed| placed.top + placed.line.height > floor + 1e-6)?;
        let at = (cut.line.paragraph, cut.line.start);
        (at != (0, 0)).then_some(at)
    }

    /// The block `request` lays out to at `constraint`.
    ///
    /// A stacked request's constraint is the box as it stands: its width is what the
    /// columns stand in and its height what each column has.
    fn place(&mut self, request: &TextRequest, constraint: MeasureConstraint) -> PlacedBlock {
        // The words wrap only when the box has a definite width and they are allowed
        // to. The column stays whether or not they wrap into it: a line that does not
        // wrap is still aligned within the box it was given.
        let column = constraint.width;
        let wrap = request.wrap && column.is_some();
        let box_height = constraint.height.unwrap_or(0.0);
        // `place_paragraphs` takes the box's own width and subtracts the insets to reach
        // the column, so the width handed in is the column plus them.
        let box_width = column.unwrap_or(0.0) + request.insets.left + request.insets.right;

        // The key holds the request's own `wrap`: whether its lines wrap follows from it
        // and the column, and its width depends on it even where they do not. A stacked
        // request's open height is a column with no end, not one of none.
        let key = key(
            request,
            column.unwrap_or(f64::NEG_INFINITY),
            match (request.flow, constraint.height) {
                (TextFlow::Stacked, None) => f64::INFINITY,
                _ => box_height,
            },
        );
        if let Some(known) = self.cache.get(&key) {
            self.reused += 1;
            return known.clone();
        }
        self.laid_out += 1;
        if request.flow == TextFlow::Stacked {
            let block = stacked::place(request, constraint, &self.kinsoku, self.fonts.as_ref());
            let bytes = block_bytes(&key, &block);
            self.cache.insert(key, block.clone(), bytes);
            return block;
        }

        // A run's casing is drawn as other letters at other sizes, so the words are
        // measured as the capitals the renderer draws.
        let resolved;
        let paragraphs = if has_caps(&request.paragraphs) {
            let mut capitals = request.paragraphs.clone();
            resolve_caps_in(&mut capitals);
            resolved = capitals;
            &resolved
        } else {
            &request.paragraphs
        };
        // A displayed equation breaks at the column it is drawn in
        // (`drawn::limit_equation_widths`); a turned request sets its characters standing
        // in a column, as drawing sets an upright body's, whose equations it leaves whole.
        let limited;
        let paragraphs = match column.filter(|_| wrap && request.flow == TextFlow::Across) {
            Some(width) if holds_equations(paragraphs) => {
                let mut displayed = paragraphs.clone();
                limit_displayed_equations(&mut displayed, width);
                limited = displayed;
                &limited
            }
            _ => paragraphs,
        };
        let columns = ColumnMeasurer::new(self.fonts.as_ref());
        let fonts: &dyn TextMeasurer = if request.flow == TextFlow::Turned {
            &columns
        } else {
            self.fonts.as_ref()
        };
        let lines = place_paragraphs(
            paragraphs,
            BlockBox {
                width: box_width,
                height: box_height,
                margin_left: request.insets.left,
                margin_right: request.insets.right,
                margin_top: request.insets.top,
                margin_bottom: request.insets.bottom,
                anchor: request.anchor,
                spc_first_last_para: request.spc_first_last_para,
                face_lines: request.face_lines,
            },
            request.default_font_size.0,
            wrap,
            request.ln_spc_reduction,
            request.font_scale,
            request.compat_ln_spc,
            &self.kinsoku,
            fonts,
        );
        // A line is as wide as its words and the room its paragraph's margins, indent
        // and bullet take beside them, by the rule the block wrapped it by. Words that
        // may wrap need the narrowest column holding them on the advance grid; words
        // that never wrap need only their own width (PowerPoint 16.114,
        // `testing/powerpoint-probes/autofit`: a `wrap="none"` box resized to 18 pt
        // Calibri `Autofit` and `Autofit text line 1`, kerned from 12 pt, needs 50.825
        // and 127.415 pt, their kerned widths 50.824 and 127.411 pt, where the column
        // holding them is 50.875 and 127.5 pt).
        let holding = |width: f64| {
            if request.wrap {
                column_holding(width)
            } else {
                width
            }
        };
        let rooms = paragraph_rooms(
            paragraphs,
            request.default_font_size.0,
            request.font_scale,
            fonts,
        );
        let mut seen = Vec::new();
        let width = lines
            .iter()
            .map(|placed| {
                let paragraph = placed.line.paragraph;
                let first = !seen.contains(&paragraph);
                if first {
                    seen.push(paragraph);
                }
                holding(placed.line.width)
                    + rooms
                        .get(paragraph)
                        .map_or(0.0, |room| room.beside_line(first))
            })
            .fold(0.0_f64, f64::max);
        let boxes: f64 = lines
            .iter()
            .map(|placed| placed.line.gap_before + placed.line.height)
            .sum();
        let foot = lines
            .last()
            .filter(|_| request.is_table_cell)
            .map_or(0.0, |placed| placed.line.foot);
        let height = boxes + foot;
        let block = PlacedBlock {
            width,
            height,
            lines,
        };
        let bytes = block_bytes(&key, &block);
        self.cache.insert(key, block.clone(), bytes);
        block
    }
}

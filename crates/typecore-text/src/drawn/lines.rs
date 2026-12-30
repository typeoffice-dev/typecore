//! The paragraph loop: every paragraph wrapped, every line stepped to its
//! baseline and set across at its alignment, its bullet beside its first
//! line (SlideGlance 1's `render_text_body_as_path`).

use typecore_font::text_model::{
    HorizontalOverflow, Paragraph, ParagraphAlignment, RunProperties, TextBody, TextVerticalType,
    VerticalAnchor, VerticalOverflow, WrapMode,
};
use typecore_font::{ColumnMeasurer, TextMeasurer, UprightMeasurer};
use typecore_units::Pt;

use super::frame::{LineShift, moves_lines, placement, shifts_of, vertical_turn};
use super::layout::{
    BodyLayout, alignment_inset_right, body_layout, is_stacked, is_vertical,
    stands_east_asian_upright,
};
use super::line_boxes::{FirstLineWrap, LineBoxes, east_asian_column_rule, first_baseline};
use super::math::paragraph_placement;
use super::overflow::cut_to_frame;
use super::paragraph::{Line, ParagraphPass};
use super::prepare::{Prepared, prepare};
use super::spread::Cluster;
use super::stacked::{CellPx, ColumnCells, StackedColumn, StackedColumns, StackedWord};
use super::warp::warp;
use super::{BlankLine, DrawRequest, DrawnBody, DrawnLine, WARP_NOT_DRAWN};
use crate::paragraph_room::{AutoNumCounters, ParagraphColumn};
use crate::text_block::{
    SpacingFaces, face_line_size, paragraph_face_line, resolve_spacing_px_opt, spacing_faces,
    text_block_height,
};
use crate::text_wrap::WrapColumn;
use crate::writing::{Direction, Writing};

/// Everything one body's lines are stepped and set by, for the paragraph
/// pass.
pub(super) struct Body<'a> {
    pub request: &'a DrawRequest<'a>,
    pub measurer: &'a dyn TextMeasurer,
    pub layout: BodyLayout,
    pub origins: &'a [Vec<usize>],
    pub stacked: bool,
    /// Whether the body stands its East Asian characters upright.
    pub upright: bool,
    pub block_top: f64,
}

/// The state that runs across paragraphs.
pub(super) struct Flow {
    pub boxes: LineBoxes,
    pub columns: StackedColumns,
    /// A stacked box's columns as they are filled.
    pub stacked: Vec<StackedColumn>,
    /// For each of `stacked`, the first of [`Self::lines`] and of [`Self::blank`] kept
    /// in it, and what its cells are set down it by.
    pub stacked_cells: Vec<(usize, usize, ColumnCells)>,
    pub current_y: f64,
    pub is_first_line: bool,
    pub shifts: Vec<LineShift>,
    pub line_index: usize,
    pub lines: Vec<DrawnLine>,
    pub blank: Vec<BlankLine>,
    pub notes: Vec<&'static str>,
}

impl Flow {
    /// The move of the next line in drawing order, counting it.
    pub(super) fn next_shift(&mut self) -> LineShift {
        let shift = self
            .shifts
            .get(self.line_index)
            .copied()
            .unwrap_or_default();
        self.line_index += 1;
        shift
    }

    /// Places a stacked line, a character in `cell`, in the columns
    /// ([`StackedColumns::place_in_words`]), keeping the column it lands in;
    /// `at` is its paragraph and its line in the paragraph, `cluster` what it
    /// is to its column and `alignment` is its paragraph's.
    pub(super) fn place_stacked(
        &mut self,
        (cell, cluster): (CellPx, Cluster),
        (opens_paragraph, hangs): (bool, bool),
        word: StackedWord,
        at: (usize, usize),
        alignment: Option<ParagraphAlignment>,
    ) {
        let opened = self
            .columns
            .place_in_words(cell, opens_paragraph, hangs, word);
        let Some(column) = self.columns.current(at.0, at.1) else {
            return;
        };
        match self.stacked.last_mut() {
            Some(last) if !opened => {
                last.pitch = column.pitch;
                last.length = column.length;
            }
            _ => {
                self.stacked.push(column);
                self.stacked_cells.push((
                    self.lines.len(),
                    self.blank.len(),
                    ColumnCells::new(alignment),
                ));
            }
        }
        if let Some((_, _, cells)) = self.stacked_cells.last_mut() {
            cells.push(cluster);
        }
    }

    /// Moves a stacked box's columns across the `width` they stand in by the share of
    /// the width they leave that `anchor` puts before them: none for `t`, half for
    /// `ctr`, all of it for `b`, to the right, or to the left for columns running right
    /// to left (`rtl`), which start at the right.
    ///
    /// Measured in PowerPoint 16.114 for Mac (four columns of 18 pt Korean, 112 pt, in a
    /// text area 201.6 pt wide, `noAutofit`): `wordArtVert` stands its first column 0,
    /// 44.9 and 89.9 pt right of the text area's left for `t`, `ctr` and `b`, and
    /// `wordArtVertRtl` its last column 89.6, 44.7 and 0 pt; the columns' top stays at
    /// the top inset under every anchor.
    pub(super) fn anchor_stacked(&mut self, width: f64, anchor: VerticalAnchor, rtl: bool) {
        let share = match anchor {
            VerticalAnchor::T => 0.0,
            VerticalAnchor::Ctr => 0.5,
            VerticalAnchor::B => 1.0,
        };
        let across = super::stacked::stacked_extent(&self.stacked).0;
        let dx = (width - across) * share * if rtl { -1.0 } else { 1.0 };
        if dx == 0.0 {
            return;
        }
        for line in &mut self.lines {
            move_line(line, LineShift { dx, dy: 0.0 });
        }
        for blank in &mut self.blank {
            blank.x += dx;
        }
    }

    /// Sets each stacked column's cells down the `room` it stands in by its paragraph's
    /// alignment ([`ColumnCells::moves`]); a column that does not wrap (`wraps`) is not
    /// spread.
    pub(super) fn align_stacked(&mut self, room: f64, wraps: bool) {
        for (i, column) in self.stacked.iter().enumerate() {
            let (first_line, first_blank, cells) = &self.stacked_cells[i];
            let ends_paragraph = self
                .stacked
                .get(i + 1)
                .is_none_or(|next| next.paragraph != column.paragraph);
            let (end_line, end_blank) = self
                .stacked_cells
                .get(i + 1)
                .map_or((self.lines.len(), self.blank.len()), |next| {
                    (next.0, next.1)
                });
            let (mut line, mut blank) = (*first_line, *first_blank);
            for (dy, spread) in cells.moves(room, column.length, (wraps, ends_paragraph)) {
                // A cell drawing nothing is kept among the blank lines, with how many lines are
                // drawn before it.
                if blank < end_blank && self.blank[blank].line <= line {
                    self.blank[blank].baseline += dy;
                    self.blank[blank].spread = spread;
                    blank += 1;
                } else if line < end_line {
                    move_line(&mut self.lines[line], LineShift { dx: 0.0, dy });
                    self.lines[line].spread = spread;
                    line += 1;
                }
            }
        }
    }

    /// Steps to the next line by `step_px` and the paragraph gap before
    /// it, unless it is the body's first.
    pub(super) fn advance(&mut self, step_pt: f64, gap_px: f64) {
        if !self.is_first_line {
            self.current_y += self.boxes.drawn_step_px(step_pt, gap_px);
        }
    }

    /// Keeps `line` moved by `shift`, when it draws anything; a line that
    /// draws nothing is kept as where a caret stands on it.
    pub(super) fn keep(&mut self, mut line: DrawnLine, shift: LineShift) {
        self.is_first_line = false;
        if line.pieces.is_empty() && line.bullet.is_none() {
            self.blank.push(BlankLine {
                paragraph: line.paragraph,
                line: self.lines.len(),
                x: line.words.0 + shift.dx,
                baseline: line.baseline + shift.dy,
                size_pt: line.size_pt,
                ascender_ratio: line.ascender_ratio,
                spread: 0.0,
                trailing: line.trailing,
            });
            return;
        }
        if shift != LineShift::default() {
            move_line(&mut line, shift);
        }
        self.lines.push(line);
    }
}

/// `line` moved by `shift`, everything on it alike.
fn move_line(line: &mut DrawnLine, shift: LineShift) {
    line.baseline += shift.dy;
    line.words = (line.words.0 + shift.dx, line.words.1 + shift.dx);
    for piece in &mut line.pieces {
        piece.x += shift.dx;
        piece.baseline += shift.dy;
        for glyph in &mut piece.glyphs {
            glyph.x += shift.dx;
            glyph.y += shift.dy;
        }
    }
    if let Some(bullet) = &mut line.bullet {
        bullet.shift(shift.dx, shift.dy);
    }
}

pub(super) fn draw(request: &DrawRequest<'_>, base: &dyn TextMeasurer) -> DrawnBody {
    let Prepared { mut body, origins } = prepare(request.body, (request.width, request.height));
    let bp = &body.body_properties;
    let turn = vertical_turn(bp.vert, request.width, request.height);
    let clip_width = (bp.horizontal_overflow == HorizontalOverflow::Clip).then_some(request.width);
    let mut drawn = DrawnBody {
        lines: Vec::new(),
        turn,
        clip_width,
        block_top: 0.0,
        not_drawn: Vec::new(),
        warp: None,
        writing: Writing::of(bp.vert, first_direction(&body)),
        blank_lines: Vec::new(),
        stacked: Vec::new(),
    };
    // A warp with no paths to bend onto draws the body unwarped, as
    // PowerPoint does.
    match warp(&body, (request.width, request.height), base) {
        Ok(Some(mut warped)) => {
            for glyph in &mut warped.glyphs {
                if let Some(&run) = origins.get(glyph.paragraph).and_then(|o| o.get(glyph.run)) {
                    glyph.run = run;
                }
            }
            drawn.warp = Some(warped);
            return drawn;
        }
        Ok(None) => {}
        Err(_) => {
            drawn.not_drawn.push(WARP_NOT_DRAWN);
            return drawn;
        }
    }
    // A body standing its text up lays its lines out as columns, pitched
    // as horizontal lines are with each baseline where a horizontal line's
    // falls; a stacked box pitches its characters as lines of text are.
    // A body standing its East Asian characters upright lays its lines out
    // by their vertical advances, which is what their cells step by.
    let columns = ColumnMeasurer::new(base);
    let upright = UprightMeasurer::new(base);
    let upright_columns = ColumnMeasurer::new(&upright);
    let turned = is_vertical(bp.vert) || bp.vert == TextVerticalType::Vert270;
    let measurer: &dyn TextMeasurer = if stands_east_asian_upright(bp.vert) {
        &upright_columns
    } else if turned {
        &columns
    } else {
        base
    };
    // Where the moved lines and the cut are read from: the layout's
    // placement, which measures columns by their horizontal advances.
    let placement_measurer: &dyn TextMeasurer = if turned { &columns } else { base };
    let stacked = is_stacked(bp.vert);
    let mut layout = body_layout(
        &body,
        (request.width, request.height),
        request.kinsoku,
        measurer,
        request.correction,
    );
    let placed = |body: &TextBody, layout: &BodyLayout| {
        placement(
            body,
            layout,
            request.kinsoku,
            request.is_table_cell,
            placement_measurer,
        )
    };
    // The paragraphs the frame cuts off whole, where a caret in them stands.
    let mut cut_off = Vec::new();
    if bp.vertical_overflow != VerticalOverflow::Overflow {
        // The cut is judged on the block at the top, as PowerPoint draws it.
        let anchored = placed(&body, &layout);
        let from_top;
        let top = if body.body_properties.anchor == VerticalAnchor::T {
            &anchored
        } else {
            let mut at_top = body.clone();
            at_top.body_properties.anchor = VerticalAnchor::T;
            from_top = placed(&at_top, &layout);
            &from_top
        };
        let shifts = shifts_of(&body, &layout, top);
        if let Some(cut) = cut_to_frame(&body, &layout, (top, &anchored), &shifts) {
            body = cut.body;
            cut_off = cut.off;
            layout = body_layout(
                &body,
                (request.width, request.height),
                request.kinsoku,
                measurer,
                request.correction,
            );
        }
    }
    let bp = &body.body_properties;
    let dims = layout.dims;
    let usable_height = dims.height - dims.margin_top - dims.margin_bottom;
    // Centre and bottom anchor within the inset rectangle, text taller
    // than it overflowing symmetrically. Only they measure the block's
    // height: a top-anchored body asks its measurer nothing for it.
    let total_height = || {
        text_block_height(
            &body,
            layout.default_font_size,
            layout.should_wrap,
            &WrapColumn::new(layout.text_width).with_kinsoku(request.kinsoku),
            layout.ln_spc_reduction,
            layout.font_scale,
            measurer,
        )
    };
    // A stacked box's anchor moves its columns across the box, not down it
    // ([`Flow::anchor_stacked`]), so its columns start at the top inset.
    let block_top = match bp.anchor {
        _ if stacked => dims.margin_top,
        VerticalAnchor::T => dims.margin_top,
        VerticalAnchor::Ctr => dims.margin_top + (usable_height - total_height()) / 2.0,
        VerticalAnchor::B => dims.margin_top + (usable_height - total_height()),
    };
    let first = first_baseline(
        &body,
        layout.default_font_size,
        layout.font_scale,
        layout.ln_spc_reduction,
        layout.default_ascender_ratio,
        request.is_table_cell,
        FirstLineWrap {
            should_wrap: layout.should_wrap,
            column: &WrapColumn::new(layout.text_width).with_kinsoku(request.kinsoku),
            compat_ln_spc: bp.compat_ln_spc,
        },
        measurer,
    );
    // A stacked box's columns restart at offsets of their own rather than
    // on whole points.
    let boxes = LineBoxes::new(first.offset_pt, !stacked).with_column_rule(east_asian_column_rule(
        &body,
        layout.default_font_size,
        layout.font_scale,
        measurer,
    ));
    let shifts = if moves_lines(bp) {
        shifts_of(&body, &layout, &placed(&body, &layout))
    } else {
        Vec::new()
    };
    let mut flow = Flow {
        current_y: block_top + boxes.first_offset_px(),
        boxes,
        // A stacked box that does not wrap holds each paragraph in one
        // column however long (PowerPoint 16.114, `testing/powerpoint-probes/autofit`:
        // two paragraphs of fourteen characters `wrap="none"` resize their
        // box to two columns, each 379.55 pt down, from a box 60 pt tall).
        stacked: Vec::new(),
        stacked_cells: Vec::new(),
        columns: StackedColumns::new(if request.body.body_properties.wrap == WrapMode::None {
            f64::INFINITY
        } else {
            usable_height
        })
        .across(
            layout.text_width,
            bp.vert == TextVerticalType::WordArtVertRtl,
        )
        .taking_words(stacked && request.is_table_cell),
        is_first_line: true,
        shifts,
        line_index: 0,
        lines: Vec::new(),
        blank: Vec::new(),
        notes: Vec::new(),
    };
    let ctx = Body {
        request,
        measurer,
        layout,
        origins: &origins,
        stacked,
        upright: stands_east_asian_upright(bp.vert),
        block_top,
    };
    let mut counters = AutoNumCounters::new();
    let mut prev_space_after_px = 0.0_f64;
    let last = body.paragraphs.len().saturating_sub(1);
    for (index, para) in body.paragraphs.iter().enumerate() {
        let pass = ParagraphPass::new(&ctx, para, index, &mut counters);
        let lines = pass.lines();
        // A spacing percent is taken of the line it stands beside ([`spacing_faces`]).
        let spacing = match &lines {
            Some(lines) => spacing_faces(para, lines, bp.face_lines, measurer),
            None => {
                let face = paragraph_face_line(para, bp.face_lines, measurer);
                SpacingFaces {
                    before: face,
                    after: face,
                }
            }
        };
        let size_pt = ctx.paragraph_size_pt(para);
        // `@spcFirstLastPara` false (the default): the first paragraph's
        // space before and the last's space after are left out.
        let space_before_px = if index == 0 && !bp.spc_first_last_para {
            0.0
        } else {
            resolve_spacing_px_opt(
                para.properties.space_before,
                face_line_size(spacing.before, size_pt),
            )
        };
        let gap_px = prev_space_after_px.max(space_before_px);
        pass.run(&mut flow, gap_px, lines);
        prev_space_after_px = if index == last && !bp.spc_first_last_para {
            0.0
        } else {
            resolve_spacing_px_opt(
                para.properties.space_after,
                face_line_size(spacing.after, size_pt),
            )
        };
    }
    if stacked {
        let wraps = request.body.body_properties.wrap != WrapMode::None;
        flow.align_stacked(usable_height, wraps);
        if !request.is_table_cell {
            flow.anchor_stacked(
                ctx.layout.text_width,
                bp.anchor,
                bp.vert == TextVerticalType::WordArtVertRtl,
            );
        }
    }
    // The last kept line's baseline: of the last line drawn, or of a line
    // drawing nothing after it.
    let last_baseline = match (flow.blank.last(), flow.lines.last()) {
        (Some(b), _) if b.line == flow.lines.len() => Some(b.baseline),
        (_, Some(l)) => Some(l.baseline),
        (Some(b), None) => Some(b.baseline),
        (None, None) => None,
    };
    for off in cut_off {
        let baseline = match (off.after_kept, last_baseline) {
            (true, Some(last)) => last + off.baseline,
            _ => off.baseline,
        };
        flow.blank.push(BlankLine {
            paragraph: off.paragraph,
            line: flow.lines.len(),
            x: off.x,
            baseline,
            size_pt: ctx.paragraph_size_pt(&off.para),
            ascender_ratio: ctx.layout.default_ascender_ratio,
            spread: 0.0,
            trailing: Vec::new(),
        });
    }
    drawn.stacked = flow.stacked;
    drawn.lines = flow.lines;
    drawn.blank_lines = flow.blank;
    drawn.block_top = block_top;
    drawn.not_drawn.extend(flow.notes);
    drawn
}

/// The base direction of `body`'s first paragraph: `@rtl`, or that of its
/// first strong character.
fn first_direction(body: &TextBody) -> Direction {
    body.paragraphs.first().map_or(Direction::LeftToRight, |p| {
        let text: String = p.runs.iter().map(|r| r.text.as_str()).collect();
        Direction::of_level(u8::from(typecore_font::base_is_rtl(
            &text,
            p.properties.rtl,
        )))
    })
}

impl Body<'_> {
    /// A paragraph's size in pt at the drawn scale.
    pub(super) fn paragraph_size_pt(&self, para: &Paragraph) -> f64 {
        crate::text_block::get_paragraph_font_size(
            para,
            self.layout.default_font_size,
            self.layout.font_scale,
            self.measurer,
        ) * self.layout.font_scale
    }

    /// The size a line's text is drawn at: its first run stating one, or
    /// the default, scaled.
    pub(super) fn line_size_pt<'p>(
        &self,
        props: impl IntoIterator<Item = &'p RunProperties>,
    ) -> f64 {
        props
            .into_iter()
            .find_map(|p| p.font_size.map(Pt::raw))
            .unwrap_or(self.layout.default_font_size)
            * self.layout.font_scale
    }

    /// The column a paragraph's lines stand in and the right inset a
    /// right-aligned line is set against.
    pub(super) fn column_of(&self, para: &Paragraph) -> (ParagraphColumn, f64) {
        let dims = self.layout.dims;
        let column_inset_right = dims.width - dims.margin_left - self.layout.text_width;
        let aligned = alignment_inset_right(
            self.request.body.body_properties.num_col,
            dims.margin_right,
            column_inset_right,
        );
        (
            ParagraphColumn::new(
                &para.properties,
                dims.width,
                dims.margin_left,
                column_inset_right,
            ),
            aligned,
        )
    }

    /// The placement of `para` across its line.
    pub(super) fn placement_of(&self, para: &Paragraph) -> super::math::ParagraphPlacement {
        paragraph_placement(
            para,
            self.request.equations,
            self.layout.default_font_size,
            self.layout.font_scale,
        )
    }

    /// Where a line of `width` px starts in `column`, by `alignment`.
    pub(super) fn line_x(&self, line: &Line, column: &ParagraphColumn, inset_right: f64) -> f64 {
        let text_start = column.left;
        let x = match line.alignment {
            Some(ParagraphAlignment::Ctr) => text_start + (column.width() - line.width) / 2.0,
            Some(ParagraphAlignment::R) => {
                self.layout.dims.width - column.margin_right_px(inset_right) - line.width
            }
            Some(
                ParagraphAlignment::L
                | ParagraphAlignment::Just
                | ParagraphAlignment::JustLow
                | ParagraphAlignment::Dist
                | ParagraphAlignment::ThaiDist,
            )
            | None => text_start,
        };
        x - line.centre_shift_px
    }
}

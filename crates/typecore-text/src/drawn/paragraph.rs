//! One paragraph's lines: wrapped in its column, each stepped to its
//! baseline, its pieces set in visual order at its alignment and its bullet
//! hung beside its first line (the paragraph half of SlideGlance 1's
//! `render_text_body_as_path`).

use std::cell::OnceCell;
use std::collections::HashMap;

use typecore_font::text_measurer::FaceLine;
use typecore_font::text_model::{Paragraph, ParagraphAlignment, RunProperties, TextRun};

use super::BlankLine;
use super::lines::{Body, Flow};
use super::math::ParagraphPlacement;
use super::pieces::{ShapedRun, Sizing, text_width};
use super::stacked::{StackedWord, cell_of_column, cell_px, hangs, stacked_words};
use crate::paragraph_room::{
    AutoNumCounters, ParagraphColumn, bullet_extent_px, first_line_shift, first_line_start_shift,
    first_text_run, paragraph_has_text, run_draws_something,
};
use crate::text_block::{
    AtomicLine, LineEnding, PX_PER_PT, compute_line_natural_height, empty_paragraph_line_height_pt,
    face_line_size, line_box, line_break, line_face_line, line_mark, on_face_line,
    paragraph_face_line, paragraph_mark, pitch_pt,
};
use crate::text_wrap::{
    LineSegment, WrapColumn, WrappedLine, hangs_past_line, shows, wrap_paragraph_in,
};

/// What a line's start is set by: its alignment, how far left of centre a
/// displayed equation sits, and its drawn width.
pub(super) struct Line {
    pub alignment: Option<ParagraphAlignment>,
    pub centre_shift_px: f64,
    pub width: f64,
}

/// What a line is sized by beside its items.
pub(super) struct LineFigures {
    /// The size its text is drawn at, which its bullet follows, in pt.
    pub size_pt: f64,
    /// Its largest size, in pt.
    pub largest_pt: f64,
    /// The ascender share of its first face.
    pub ascender: f64,
    /// Its highlight band.
    pub band: Option<(f64, f64)>,
    /// What ends it.
    pub ending: LineEnding,
}

/// One item of a line in logical order: a run's piece, or a tab's advance.
pub(super) enum Item<'a> {
    Run(Box<ShapedRun<'a>>),
    Tab { advance: f64 },
}

impl Item<'_> {
    /// How far the item reaches along the line as it is placed.
    pub(super) fn width(&self) -> f64 {
        match self {
            Item::Run(run) => run.placed.width,
            Item::Tab { advance } => *advance,
        }
    }

    /// How much of a line spread over its column the item holds before it is spread
    /// ([`ShapedRun::advance`]).
    pub(super) fn advance(&self) -> f64 {
        match self {
            Item::Run(run) => run.advance(),
            Item::Tab { advance } => *advance,
        }
    }
}

/// One paragraph being laid out.
pub(super) struct ParagraphPass<'a> {
    pub(super) ctx: &'a Body<'a>,
    pub(super) para: &'a Paragraph,
    pub(super) index: usize,
    pub(super) bullet_text: Option<String>,
    pub(super) column: ParagraphColumn,
    pub(super) inset_right: f64,
    pub(super) bullet_x: f64,
    /// How far before the first line's text a bullet stands where the line is not start-aligned
    /// ([`ParagraphColumn::bullet_to_text`]).
    pub(super) bullet_to_text: f64,
    pub(super) first_line_offset: f64,
    pub(super) first_line_start_shift: f64,
    pub(super) placement: ParagraphPlacement,
    /// The face line the paragraph's lines are stepped by, where the body sets its lines
    /// by their faces' own lines ([`on_face_line`]).
    pub(super) face: Option<FaceLine>,
    /// What every line with nothing on it takes ([`Self::blank`]).
    blank: OnceCell<BlankSize>,
}

/// The size of a line with nothing on it, which is its paragraph's.
#[derive(Clone, Copy)]
struct BlankSize {
    /// The size its paragraph is drawn at, in pt.
    size_pt: f64,
    /// The natural height of the paragraph's tallest run, in pt.
    natural: f64,
}

impl<'a> ParagraphPass<'a> {
    pub(super) fn new(
        ctx: &'a Body<'a>,
        para: &'a Paragraph,
        index: usize,
        counters: &mut AutoNumCounters,
    ) -> Self {
        let layout = &ctx.layout;
        let (column, inset_right) = ctx.column_of(para);
        let bullet_text = counters.next_bullet(&para.properties, paragraph_has_text(para));
        // A bullet wider than its hanging indent pushes the first line's
        // text to the bullet's end.
        let shift = first_line_shift(
            para,
            bullet_text.as_deref(),
            column,
            layout.default_font_size,
            layout.font_scale,
            ctx.measurer,
            None,
        );
        // The bullet's drawing starts at its anchor, its left edge, or its
        // right edge brought back by its own width for a right-to-left
        // paragraph.
        let bullet_width = bullet_extent_px(
            para,
            bullet_text.as_deref(),
            layout.default_font_size,
            layout.font_scale,
            ctx.measurer,
            None,
        );
        let bullet_x = if para.properties.rtl {
            column.bullet_anchor - bullet_width
        } else {
            column.bullet_anchor
        };
        // The first line starts in by the bullet's push, or by `indent`
        // when no bullet is drawn, and its start moves as its alignment
        // says, in the paragraph's direction.
        let first_line_offset = column.first_line_offset(bullet_width > 0.0, shift);
        let bullet_to_text = column.bullet_to_text(para.properties.rtl, shift);
        Self {
            ctx,
            para,
            index,
            first_line_start_shift: first_line_start_shift(&para.properties, first_line_offset),
            bullet_text,
            column,
            inset_right,
            bullet_x,
            bullet_to_text,
            first_line_offset,
            placement: ctx.placement_of(para),
            face: paragraph_face_line(
                para,
                ctx.request.body.body_properties.face_lines,
                ctx.measurer,
            ),
            blank: OnceCell::new(),
        }
    }

    /// The size of the paragraph's lines with nothing on them, read from its runs once.
    fn blank(&self) -> BlankSize {
        *self.blank.get_or_init(|| {
            let layout = &self.ctx.layout;
            let natural = compute_line_natural_height(
                &self.para.runs,
                layout.default_font_size,
                layout.font_scale,
                self.ctx.measurer,
            );
            BlankSize {
                size_pt: self.ctx.paragraph_size_pt(self.para),
                natural: if natural > 0.0 {
                    natural
                } else {
                    layout.default_natural_height_pt
                },
            }
        })
    }

    pub(super) fn sizing(&self) -> Sizing {
        Sizing {
            default_font_size: self.ctx.layout.default_font_size,
            font_scale: self.ctx.layout.font_scale,
        }
    }

    /// The run (as the body states it) a placed run came from.
    pub(super) fn origin(&self, run: usize) -> usize {
        self.ctx
            .origins
            .get(self.index)
            .and_then(|o| o.get(run))
            .copied()
            .unwrap_or(run)
    }

    /// The paragraph broken into lines in its column, where it is drawn by its lines:
    /// `None` for a paragraph that draws nothing and one that does not wrap.
    pub(super) fn lines(&self) -> Option<Vec<WrappedLine>> {
        let ctx = self.ctx;
        let layout = &ctx.layout;
        if !self.para.runs.iter().any(run_draws_something) {
            return None;
        }
        // `<a:br/>` breaks a `wrap="none"` line too.
        if !layout.should_wrap && !self.para.runs.iter().any(|r| r.text.contains('\n')) {
            return None;
        }
        let rtl = self.para.properties.rtl;
        let room = if layout.should_wrap {
            self.column.width()
        } else {
            f64::INFINITY
        };
        Some(wrap_paragraph_in(
            self.para,
            &WrapColumn {
                width: room,
                first_line_width: room - self.first_line_offset,
                kinsoku: ctx.request.kinsoku.clone(),
                line_start: self.column.tab_origin(rtl),
                first_line_start: self.column.tab_origin(rtl) + self.first_line_offset,
            },
            layout.scaled_default_font_size_pt,
            layout.font_scale,
            ctx.measurer,
        ))
    }

    /// Draws the paragraph, its first line `gap_px` below the last, broken into `lines`
    /// ([`Self::lines`]).
    pub(super) fn run(self, flow: &mut Flow, gap_px: f64, lines: Option<Vec<WrappedLine>>) {
        let ctx = self.ctx;
        let layout = &ctx.layout;
        let size_pt = ctx.paragraph_size_pt(self.para);
        if !self.para.runs.iter().any(run_draws_something) {
            // A stacked box gives an empty paragraph a column of its own,
            // its mark's cell (PowerPoint 16.114,
            // `testing/powerpoint-probes/caret-places`, `stack_empty`).
            if ctx.stacked {
                self.blank_line(flow, 0, gap_px, Vec::new());
                return;
            }
            let box_pt = if size_pt > 0.0 {
                size_pt
            } else {
                layout.scaled_default_font_size_pt
            };
            let (step_pt, step_ascender) =
                on_face_line(self.face, box_pt, layout.default_ascender_ratio);
            let step = flow.boxes.step(
                (self.index, 0),
                empty_paragraph_line_height_pt(
                    self.para,
                    face_line_size(self.face, size_pt),
                    face_line_size(self.face, layout.scaled_default_font_size_pt),
                ),
                step_pt,
                step_ascender,
                AtomicLine::default(),
            );
            flow.advance(step, gap_px);
            self.record_blank(
                flow,
                (box_pt, layout.default_ascender_ratio),
                true,
                Vec::new(),
            );
            flow.is_first_line = false;
            return;
        }
        match lines {
            Some(wrapped) => self.wrapped(flow, gap_px, &wrapped),
            None => self.unwrapped(flow, gap_px),
        }
    }

    /// A paragraph broken into `wrapped` lines in its column.
    fn wrapped(&self, flow: &mut Flow, gap_px: f64, wrapped: &[WrappedLine]) {
        let ctx = self.ctx;
        let layout = &ctx.layout;
        let words = if ctx.stacked {
            self.stacked_words_of(wrapped)
        } else {
            Vec::new()
        };
        let mut trailing = self.trailing_advances(wrapped);
        for (line_index, line) in wrapped.iter().enumerate() {
            let gap = if line_index == 0 { gap_px } else { 0.0 };
            let trailing = trailing
                .get_mut(line_index)
                .map(std::mem::take)
                .unwrap_or_default();
            if line.segments.is_empty() {
                self.blank_line(flow, line_index, gap, trailing);
                continue;
            }
            let (size_pt, ascender) = line_box(
                &line.segments,
                line_mark(self.para, wrapped, line_index),
                layout.default_font_size,
                layout.font_scale,
                layout.default_ascender_ratio,
                ctx.measurer,
            );
            if ctx.stacked {
                let first = line.segments.first();
                let props = first
                    .map_or(&RunProperties::default(), |s| &s.properties)
                    .clone();
                let text = first.map_or("", |s| s.text.as_str());
                let cell = cell_px(ctx.measurer, text, &props, size_pt);
                flow.place_stacked(
                    (
                        cell,
                        cell_of_column(text.chars().next(), cell, size_pt, &props),
                    ),
                    (line_index == 0, hangs(text, &props, ctx.request.kinsoku)),
                    words.get(line_index).copied().unwrap_or_default(),
                    (self.index, line_index),
                    self.para.properties.alignment,
                );
                flow.current_y = ctx.block_top + flow.columns.baseline();
                if !flow.columns.shows() {
                    flow.next_shift();
                    flow.is_first_line = false;
                    continue;
                }
            } else {
                let natural = compute_line_natural_height(
                    &line.segments,
                    layout.default_font_size,
                    layout.font_scale,
                    ctx.measurer,
                );
                let face = line_face_line(
                    line.segments
                        .iter()
                        .map(|s| (s.text.as_str(), &s.properties)),
                    None,
                    ctx.request.body.body_properties.face_lines,
                    ctx.measurer,
                )
                .or(self.face);
                let (step_pt, step_ascender) = on_face_line(face, size_pt, ascender);
                let text_pitch = pitch_pt(
                    self.para,
                    step_pt,
                    natural,
                    layout.ln_spc_reduction,
                    ctx.request.body.body_properties.compat_ln_spc,
                );
                // An equation is drawn at the size it was typeset at, so
                // the line's box holds it above and below its baseline.
                let atomic = AtomicLine::of(
                    &line.segments,
                    layout.default_font_size,
                    layout.font_scale,
                    ctx.measurer,
                );
                let step_px = atomic.pitch_pt(text_pitch, step_pt, step_ascender) * PX_PER_PT;
                let pitch = if atomic.is_empty() {
                    step_px / PX_PER_PT
                } else {
                    text_pitch
                };
                let step = flow.boxes.step(
                    (self.index, line_index),
                    pitch,
                    step_pt,
                    step_ascender,
                    atomic,
                );
                flow.advance(step, gap);
            }
            let items: Vec<(Item, &str)> = line
                .segments
                .iter()
                .map(|s| (self.item(s, flow), s.text.as_str()))
                .collect();
            let next = wrapped.get(line_index + 1);
            let broken = line_break(&self.para.runs, line, next);
            let band_runs = line
                .segments
                .iter()
                .filter(|s| !s.text.is_empty())
                .map(|s| (s.text.as_str(), &s.properties, s.source_run));
            let band = self.highlight_band(band_runs, broken);
            let mut drawn = self.set_line(
                flow,
                items,
                LineFigures {
                    size_pt,
                    largest_pt: self.largest_size_pt(&line.segments),
                    ascender,
                    band,
                    ending: match (next, line.broken) {
                        (None, _) => LineEnding::Paragraph,
                        (_, true) => LineEnding::Break,
                        (_, false) => LineEnding::Wrap,
                    },
                },
                line_index == 0,
            );
            drawn.trailing = trailing;
            let shift = flow.next_shift();
            flow.keep(drawn, shift);
        }
    }

    /// For each line of `wrapped`, how far each white space character
    /// after its words advances ([`super::DrawnLine::trailing`]): the tabs
    /// it ends in, as far as the stops they reached, and the spaces that hang
    /// past its end ([`hangs_past_line`]), those a break consumed and those a
    /// wrapped line did not open with among them, all of which PowerPoint
    /// keeps on the line they follow, past its words and past the frame's
    /// edge alike. Read by walking the paragraph's characters against the
    /// lines' text. Every line's list is empty in a stacked body, whose
    /// spaces are cells of their own, and from the first line whose text the
    /// walk cannot match.
    fn trailing_advances(&self, wrapped: &[WrappedLine]) -> Vec<Vec<f64>> {
        let mut out = vec![Vec::new(); wrapped.len()];
        if self.ctx.stacked {
            return out;
        }
        let chars: Vec<(char, usize)> = self
            .para
            .runs
            .iter()
            .enumerate()
            .flat_map(|(run, r)| r.text.chars().map(move |c| (c, run)))
            .collect();
        // Each white space character's advance in each run, measured once.
        let mut measured: HashMap<(char, usize), f64> = HashMap::new();
        let mut at = 0;
        for (line, list) in wrapped.iter().zip(out.iter_mut()) {
            for segment in &line.segments {
                for c in segment.text.chars() {
                    if !chars.get(at).is_some_and(|(held, _)| shows(c, *held)) {
                        list.clear();
                        return out;
                    }
                    at += 1;
                }
                match segment.tab_advance {
                    Some(advance) => list.push(advance),
                    None => list.clear(),
                }
            }
            while let Some(&(c, run)) = chars.get(at)
                && (hangs_past_line(c) || c == '\r')
            {
                let advance = *measured.entry((c, run)).or_insert_with(|| {
                    let props = &self.para.runs[run].properties;
                    text_width(self.ctx.measurer, self.sizing(), &c.to_string(), props)
                });
                list.push(advance);
                at += 1;
            }
            if chars.get(at).is_some_and(|(c, _)| *c == '\n') {
                at += 1;
            }
        }
        out
    }

    /// A paragraph that does not wrap: its runs on one line.
    fn unwrapped(&self, flow: &mut Flow, gap_px: f64) {
        let ctx = self.ctx;
        let layout = &ctx.layout;
        let natural = compute_line_natural_height(
            &self.para.runs,
            layout.default_font_size,
            layout.font_scale,
            ctx.measurer,
        );
        let (size_pt, ascender) = line_box(
            &self.para.runs,
            paragraph_mark(self.para),
            layout.default_font_size,
            layout.font_scale,
            layout.default_ascender_ratio,
            ctx.measurer,
        );
        let (step_pt, step_ascender) = on_face_line(self.face, size_pt, ascender);
        let step = flow.boxes.step(
            (self.index, usize::MAX),
            pitch_pt(
                self.para,
                step_pt,
                natural,
                layout.ln_spc_reduction,
                ctx.request.body.body_properties.compat_ln_spc,
            ),
            step_pt,
            step_ascender,
            AtomicLine::of(
                &self.para.runs,
                layout.default_font_size,
                layout.font_scale,
                ctx.measurer,
            ),
        );
        flow.advance(step, gap_px);
        let runs: Vec<(usize, &TextRun)> = self
            .para
            .runs
            .iter()
            .enumerate()
            .filter(|(_, r)| run_draws_something(r))
            .collect();
        let items: Vec<(Item, &str)> = runs
            .iter()
            .map(|(index, run)| {
                let shaped = ShapedRun::new(
                    ctx.measurer,
                    self.sizing(),
                    (&run.text, &run.properties, self.origin(*index)),
                    (flow.current_y, ctx.upright),
                    &mut flow.notes,
                );
                (Item::Run(Box::new(shaped)), run.text.as_str())
            })
            .collect();
        let band = self.highlight_band(
            runs.iter()
                .map(|(index, r)| (r.text.as_str(), &r.properties, *index)),
            None,
        );
        // The bullet of a line that does not wrap is sized by the first run
        // with text.
        let bullet_size = ctx.line_size_pt(first_text_run(self.para).map(|r| &r.properties));
        let drawn = self.set_line(
            flow,
            items,
            LineFigures {
                size_pt: bullet_size,
                largest_pt: self.largest_size_pt(&self.para.runs),
                ascender,
                band,
                ending: LineEnding::Paragraph,
            },
            true,
        );
        let shift = flow.next_shift();
        flow.keep(drawn, shift);
    }

    /// A segment of a wrapped line as an item placed from `x = 0` on the
    /// line's baseline.
    fn item<'s>(&self, segment: &'s LineSegment, flow: &mut Flow) -> Item<'s> {
        match segment.tab_advance {
            Some(advance) => Item::Tab { advance },
            None => Item::Run(Box::new(ShapedRun::new(
                self.ctx.measurer,
                self.sizing(),
                (
                    &segment.text,
                    &segment.properties,
                    self.origin(segment.source_run),
                ),
                (flow.current_y, self.ctx.upright),
                &mut flow.notes,
            ))),
        }
    }

    /// What each stacked line of `wrapped` is to its word ([`stacked_words`]),
    /// each line's cell read at its own size.
    fn stacked_words_of(&self, wrapped: &[WrappedLine]) -> Vec<StackedWord> {
        let layout = &self.ctx.layout;
        let lines: Vec<(&str, f64)> = wrapped
            .iter()
            .map(|line| {
                let Some(first) = line.segments.first() else {
                    return ("", 0.0);
                };
                let (size_pt, _) = line_box(
                    &line.segments,
                    None,
                    layout.default_font_size,
                    layout.font_scale,
                    layout.default_ascender_ratio,
                    self.ctx.measurer,
                );
                let cell = cell_px(self.ctx.measurer, &first.text, &first.properties, size_pt);
                (first.text.as_str(), cell.pitch)
            })
            .collect();
        stacked_words(&lines)
    }

    /// A wrapped line that holds nothing but spaces hanging past its end,
    /// whose advances are `trailing`: it is as high as its paragraph's text,
    /// or an empty cell in a stacked box.
    fn blank_line(&self, flow: &mut Flow, line_index: usize, gap: f64, trailing: Vec<f64>) {
        let ctx = self.ctx;
        let layout = &ctx.layout;
        let BlankSize { size_pt, natural } = self.blank();
        if ctx.stacked {
            let props = self
                .para
                .runs
                .first()
                .map_or_else(RunProperties::default, |r| r.properties.clone());
            let cell = cell_px(ctx.measurer, "", &props, size_pt);
            flow.place_stacked(
                (cell, cell_of_column(Some(' '), cell, size_pt, &props)),
                (line_index == 0, false),
                StackedWord::default(),
                (self.index, line_index),
                self.para.properties.alignment,
            );
            flow.current_y = ctx.block_top + flow.columns.baseline();
            let shift = flow.next_shift();
            flow.blank.push(BlankLine {
                paragraph: self.index,
                line: flow.lines.len(),
                x: self.column.left + flow.columns.x_for(0.0) + shift.dx,
                baseline: flow.current_y + shift.dy,
                size_pt,
                ascender_ratio: layout.default_ascender_ratio,
                spread: 0.0,
                trailing: Vec::new(),
            });
            flow.is_first_line = false;
            return;
        } else {
            let (step_pt, step_ascender) =
                on_face_line(self.face, size_pt, layout.default_ascender_ratio);
            let step_px = pitch_pt(
                self.para,
                step_pt,
                natural,
                layout.ln_spc_reduction,
                ctx.request.body.body_properties.compat_ln_spc,
            ) * PX_PER_PT;
            let step = flow.boxes.step(
                (self.index, line_index),
                step_px / PX_PER_PT,
                step_pt,
                step_ascender,
                AtomicLine::default(),
            );
            flow.advance(step, gap);
        }
        self.record_blank(
            flow,
            (size_pt, layout.default_ascender_ratio),
            line_index == 0,
            trailing,
        );
        flow.is_first_line = false;
    }

    /// Keeps the line just stepped to, which draws nothing, as where a
    /// caret stands on it: at its alignment's start for no width, moved
    /// as the next line in drawing order is, its strip `size_pt` with
    /// `ascender` of it above the baseline, and the advances of the spaces on
    /// it `trailing`.
    fn record_blank(
        &self,
        flow: &mut Flow,
        (size_pt, ascender): (f64, f64),
        first_line: bool,
        trailing: Vec<f64>,
    ) {
        let mut x = self.ctx.line_x(
            &Line {
                alignment: self.placement.alignment,
                centre_shift_px: self.placement.centre_shift_px,
                width: 0.0,
            },
            &self.column,
            self.inset_right,
        );
        if first_line {
            x += self.first_line_start_shift;
        }
        let shift = flow.next_shift();
        flow.blank.push(BlankLine {
            paragraph: self.index,
            line: flow.lines.len(),
            x: x + shift.dx,
            baseline: flow.current_y + shift.dy,
            size_pt,
            ascender_ratio: ascender,
            spread: 0.0,
            trailing,
        });
    }
}

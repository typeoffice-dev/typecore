//! A paragraph's line set across at its alignment: its pieces in visual
//! order, its bullet, the box its gradients are laid over and its highlight
//! band (the line half of SlideGlance 1's `render_text_body_as_path`).

use std::sync::Arc;

use typecore_font::text_model::{BulletType, RunProperties};
use typecore_font::visual_order;

use super::lines::Flow;
use super::paragraph::{Item, Line, LineFigures, ParagraphPass};
use super::pieces::{bullet_glyphs, shifted_all, text_width};
use super::{DrawnBullet, DrawnLine};
use crate::paragraph_room::{
    bullet_style, first_text_run, picture_bullet_size_px, run_draws_something, start_aligned,
};
use crate::text_block::{PX_PER_PT, SegmentLike};
use crate::text_wrap::hangs_past_line;

impl ParagraphPass<'_> {
    /// How far a highlight on a line of `runs` (text, properties, run
    /// index as placed) reaches above and below its baseline, measured only
    /// where one of them is highlighted; `line_break` is the break the line
    /// ends in, whose face reaches as far as its own.
    pub(super) fn highlight_band<'r>(
        &self,
        runs: impl Iterator<Item = (&'r str, &'r RunProperties, usize)> + Clone,
        line_break: Option<&RunProperties>,
    ) -> Option<(f64, f64)> {
        let highlighted = self.ctx.request.highlighted;
        if !runs
            .clone()
            .any(|(_, _, run)| highlighted(self.index, self.origin(run)))
        {
            return None;
        }
        let sizing = self.sizing();
        let reaches = runs
            .map(|(text, props, _)| (text, props))
            .chain(line_break.map(|props| ("", props)))
            .flat_map(|(text, props)| {
                let size = sizing.of_line(props);
                self.ctx
                    .measurer
                    .drawn_decoration_metrics(text, props)
                    .into_iter()
                    .map(move |metrics| (size, metrics))
            });
        let (above, below) = typecore_font::decoration::highlight_band_pt(reaches)?;
        Some((above * PX_PER_PT, below * PX_PER_PT))
    }

    /// The largest size among `segments`, in pt at the drawn scale: a
    /// small gradient run beside a large black one is laid over the large
    /// one's box.
    pub(super) fn largest_size_pt<S: SegmentLike>(&self, segments: &[S]) -> f64 {
        let layout = &self.ctx.layout;
        segments
            .iter()
            .map(|s| {
                s.properties()
                    .line_size()
                    .map_or(layout.default_font_size, typecore_units::Pt::raw)
            })
            .fold(0.0, f64::max)
            * layout.font_scale
    }

    /// `items` (logical order, each placed from `x = 0`) set across the
    /// line at its alignment in visual order, over its column where the
    /// alignment fills it ([`Self::fill`]), with the bullet on a first
    /// line.
    pub(super) fn set_line(
        &self,
        flow: &Flow,
        mut items: Vec<(Item<'_>, &str)>,
        figures: LineFigures,
        first_line: bool,
    ) -> DrawnLine {
        let ctx = self.ctx;
        let trailing = trailing_space(&items, |props, kept| {
            text_width(ctx.measurer, self.sizing(), kept, props)
        });
        let filled = self.fill(&mut items, figures.ending, first_line);
        let width: f64 = items.iter().map(|(item, _)| item.width()).sum();
        let texts: Vec<&str> = items.iter().map(|(_, text)| *text).collect();
        let order = visual_order(&texts, self.para.properties.rtl);
        let start = ctx.line_x(
            &Line {
                alignment: self.placement.alignment,
                centre_shift_px: self.placement.centre_shift_px,
                width,
            },
            &self.column,
            self.inset_right,
        );
        let mut x = if ctx.stacked {
            self.column.left + flow.columns.x_for(width)
        } else {
            start
        };
        if first_line {
            x += self.first_line_start_shift;
        }
        x += if self.para.properties.rtl {
            -filled.inwards
        } else {
            filled.inwards
        };
        let left = x;
        let widths: Vec<f64> = items.iter().map(|(item, _)| item.width()).collect();
        let mut slots: Vec<Option<Item>> = items.into_iter().map(|(item, _)| Some(item)).collect();
        let mut pieces = Vec::with_capacity(slots.len());
        for index in order {
            match slots.get_mut(index).and_then(Option::take) {
                Some(Item::Run(run)) => {
                    pieces.extend(shifted_all(run.placed, x));
                }
                Some(Item::Tab { .. }) | None => {}
            }
            x += widths.get(index).copied().unwrap_or(0.0);
        }
        let (mut words_left, mut words_right) = if self.para.properties.rtl {
            (left + trailing, left + width)
        } else {
            (left, left + width - trailing)
        };
        let bullet_x = self.bullet_x_at(left, width);
        let bullet = first_line
            .then(|| self.bullet(figures.size_pt, flow.current_y, bullet_x))
            .flatten();
        if bullet.is_some() && self.bullet_text.is_some() {
            words_left = words_left.min(bullet_x);
            words_right = words_right.max(bullet_x);
        }
        DrawnLine {
            paragraph: self.index,
            baseline: flow.current_y,
            words: (words_left, words_right),
            size_pt: figures.largest_pt,
            ascender_ratio: figures.ascender,
            highlight_band: figures.band,
            bullet,
            pieces,
            trailing: Vec::new(),
            spread: filled.spread,
        }
    }

    /// Where the first line's bullet starts when the line stands across `left` to
    /// `left + width`: at the margin for a start-aligned line, else before the line's text
    /// in the paragraph's direction (for a right-to-left paragraph, past the line's right end,
    /// the bullet drawn leftwards from its anchor: its left edge a bullet's width in).
    fn bullet_x_at(&self, left: f64, width: f64) -> f64 {
        if start_aligned(&self.para.properties) {
            return self.bullet_x;
        }
        if self.para.properties.rtl {
            let bullet_width = self.column.bullet_anchor - self.bullet_x;
            left + width + self.bullet_to_text - bullet_width
        } else {
            left - self.bullet_to_text
        }
    }

    /// The paragraph's bullet beside text of `text_size_pt` on the
    /// baseline `baseline`: its glyphs, or its picture.
    fn bullet(&self, text_size_pt: f64, baseline: f64, x: f64) -> Option<DrawnBullet> {
        if let Some(text) = &self.bullet_text {
            let first = first_text_run(self.para).map(|r| &r.properties);
            let (glyphs, size_pt) = bullet_glyphs(
                self.ctx.measurer,
                text,
                &self.para.properties,
                first,
                text_size_pt,
                (x, baseline),
            );
            let follows = self
                .para
                .runs
                .iter()
                .position(run_draws_something)
                .map(|run| self.origin(run));
            return Some(DrawnBullet::Text {
                text: text.clone(),
                size_pt,
                baseline,
                glyphs,
                style: bullet_style(&self.para.properties, first),
                follows,
            });
        }
        let side = picture_bullet_size_px(&self.para.properties, text_size_pt)?;
        let Some(BulletType::Picture { bytes, mime }) = self.para.properties.bullet.as_ref() else {
            return None;
        };
        Some(DrawnBullet::Picture {
            x,
            baseline,
            side,
            bytes: Arc::clone(bytes),
            mime: mime.clone(),
        })
    }
}

/// The width of the spaces ([`hangs_past_line`]) and the tabs that end a
/// line's words, which the box a gradient is laid over leaves out: `items` in
/// logical order, and `measure` the width of a run's text with the spaces at
/// its end taken off.
fn trailing_space(
    items: &[(Item<'_>, &str)],
    measure: impl Fn(&RunProperties, &str) -> f64,
) -> f64 {
    let mut trailing = 0.0;
    for (item, text) in items.iter().rev() {
        let kept = text.trim_end_matches(|c| hangs_past_line(c) || c == '\t');
        if kept.is_empty() {
            trailing += item.width();
            continue;
        }
        if kept.len() < text.len()
            && let Item::Run(run) = item
        {
            trailing += (item.width() - measure(run.props, kept)).max(0.0);
        }
        break;
    }
    trailing
}

//! What a command would make of the page, drawn over it while the person rests on the row that
//! runs it and nothing is changed yet: the frame of the layout it makes with its name tag, a
//! dashed box where each element it moves would stand, that element faint where it stands now,
//! and what it changes in words under them all.
//!
//! It takes the place of the frames and handles of what is selected, which would stand between
//! the two. A frame costs a veil and a box an element that moves; the page's picture is not
//! drawn again.

use egui::text::{LayoutJob, TextFormat};
use egui::{
    FontId, Galley, Id, Painter, Pos2, Rect, Role, Sense, Shape, Stroke, Ui, UiBuilder, WidgetInfo,
    pos2,
};
use std::sync::Arc;
use typecore_draw::{NodeKey, Point, Rect as PageRect};
use typecore_render::boxes::edit::ElementFrame;

use crate::drag_tip;
use crate::hit::Answers;
use crate::layout_marks::{self, LayoutMark, LayoutStanding, LayoutTag};
use crate::style::OverlayStyle;
use crate::transform::PageTransform;

/// The size of the lines after the first, in screen points.
const MORE_SIZE: f32 = 11.0;
/// The space between the words and what they stand under.
const WORDS_BELOW: f32 = 8.0;

/// What a command would make of the page, which the owner of the canvas gives while it is shown.
#[derive(Clone, Debug, PartialEq)]
pub struct LayoutPreview {
    pub layout: PreviewedLayout,
    /// The elements that move, each with where it would stand on the page, page px.
    pub moved: Vec<(NodeKey, ElementFrame)>,
    /// What it changes, in the app's language: a line, and smaller ones under it.
    pub words: Vec<String>,
}

/// The layout a preview is about.
#[derive(Clone, Debug, PartialEq)]
pub enum PreviewedLayout {
    /// One the command makes: its frame, page px, and the words of its name tag.
    Made { frame: PageRect, tag: String },
    /// One the command takes apart.
    TakenApart(NodeKey),
    /// One the command keeps: its frame as it would be, page px, and the words of its name tag.
    Kept {
        key: NodeKey,
        frame: PageRect,
        tag: String,
    },
}

/// What is drawn of a preview, on the screen.
#[derive(Clone, Debug, PartialEq)]
pub struct PreviewMarks {
    /// The frame of the layout it makes or keeps and its name tag.
    pub made: Option<(Rect, LayoutTag)>,
    /// The boxes of the elements that move, where they stand now.
    pub from: Vec<[Pos2; 4]>,
    /// Their boxes where they would stand.
    pub to: Vec<[Pos2; 4]>,
    /// The box of the words and the words themselves.
    pub words: Option<(Rect, Vec<String>)>,
}

/// The box that holds every point of `boxes`.
fn around<'a>(boxes: impl Iterator<Item = &'a [Pos2; 4]>) -> Rect {
    boxes.flatten().fold(Rect::NOTHING, |mut all, p| {
        all.extend_with(*p);
        all
    })
}

/// Where a box of `size` stands for what covers `about`: under its left end, over it (over the
/// name tag `tag` as well) where that is out of sight in `clip`, and in sight in any case.
fn words_at(about: Rect, tag: Option<Rect>, size: egui::Vec2, clip: Rect) -> Pos2 {
    let x = about.left().min(clip.right() - size.x).max(clip.left());
    let under = about.bottom() + WORDS_BELOW;
    let top = tag.map_or(about.top(), |t| about.top().min(t.top()));
    let over = top - WORDS_BELOW - size.y;
    let y = match (under + size.y <= clip.bottom(), over >= clip.top()) {
        (true, _) => under,
        (false, true) => over,
        (false, false) => (clip.bottom() - size.y).max(clip.top()),
    };
    pos2(x, y)
}

/// The box the words `lines` stand in for what covers `about` ([`words_at`]).
pub(crate) fn words_rect(
    painter: &Painter,
    about: Rect,
    tag: Option<Rect>,
    lines: &[String],
    style: &OverlayStyle,
) -> Rect {
    let clip = painter.clip_rect();
    let galley = laid_out(
        painter,
        lines,
        clip.width() - drag_tip::PADDING.x * 2.0,
        style,
    );
    let size = galley.size() + drag_tip::PADDING * 2.0;
    Rect::from_min_size(words_at(about, tag, size, clip), size)
}

/// Draws the words `lines` in their box `rect` ([`words_rect`]).
pub(crate) fn paint_words(painter: &Painter, rect: Rect, lines: &[String], style: &OverlayStyle) {
    let width = painter.clip_rect().width() - drag_tip::PADDING.x * 2.0;
    let galley = laid_out(painter, lines, width, style);
    drag_tip::paint_box(painter, rect, galley, style);
}

/// The words `lines` laid out, the first in the size of a tip and the others smaller and
/// quieter, no wider than `width`.
fn laid_out(painter: &Painter, lines: &[String], width: f32, style: &OverlayStyle) -> Arc<Galley> {
    let mut job = LayoutJob::default();
    job.wrap.max_width = width;
    for (i, line) in lines.iter().enumerate() {
        let (size, color) = match i {
            0 => (drag_tip::FONT, style.tip_text),
            _ => (MORE_SIZE, style.tip_note),
        };
        let format = TextFormat::simple(FontId::proportional(size), color);
        if i > 0 {
            job.append("\n", 0.0, format.clone());
        }
        job.append(line, 0.0, format);
    }
    painter.layout_job(job)
}

/// The marks of `preview` on the page read through `slide`, placed by `t` and kept in sight by
/// `painter`. `layouts`, the marks of the layouts around the selection, lose what it stands in
/// place of.
pub(crate) fn marks(
    preview: &LayoutPreview,
    slide: &dyn Answers,
    layouts: &mut Vec<LayoutMark>,
    t: &PageTransform,
    painter: &Painter,
    style: &OverlayStyle,
) -> PreviewMarks {
    let screen = |p: Point| t.to_screen(p.x, p.y);
    let mut about = Rect::NOTHING;
    if let PreviewedLayout::Kept { key, .. } = &preview.layout {
        layouts.retain(|mark| mark.key != *key);
    }
    let made = match &preview.layout {
        PreviewedLayout::Made { frame, tag } | PreviewedLayout::Kept { frame, tag, .. } => {
            let frame = t.rect_to_screen(*frame);
            about = frame;
            Some((
                frame,
                layout_marks::name_tag(painter, frame, tag.clone(), false),
            ))
        }
        PreviewedLayout::TakenApart(_) => None,
    };
    for mark in layouts {
        mark.gaps.clear();
        mark.room.clear();
        let own = matches!(&preview.layout, PreviewedLayout::TakenApart(key) if mark.key == *key);
        if own {
            about = mark.frame;
        }
        // The frame of a layout is all that goes where its elements stay: it is drawn as
        // leaving.
        if !own || preview.moved.is_empty() {
            mark.standing = LayoutStanding::Outer;
            mark.tag = None;
        }
    }
    let from: Vec<[Pos2; 4]> = preview
        .moved
        .iter()
        .filter_map(|(key, _)| Some(slide.element(key)?.corners().map(screen)))
        .collect();
    let to: Vec<[Pos2; 4]> = preview
        .moved
        .iter()
        .map(|(_, frame)| frame.corners().map(screen))
        .collect();
    let about = about.union(around(to.iter()));
    let words = (!preview.words.is_empty() && about.is_positive()).then(|| {
        let tag = made.as_ref().map(|(_, tag)| tag.rect);
        let rect = words_rect(painter, about, tag, &preview.words, style);
        (rect, preview.words.clone())
    });
    PreviewMarks {
        made,
        from,
        to,
        words,
    }
}

/// Draws `marks` in `style`.
pub(crate) fn paint(marks: &PreviewMarks, painter: &Painter, style: &OverlayStyle) {
    for q in &marks.from {
        painter.add(Shape::convex_polygon(q.to_vec(), style.veil, Stroke::NONE));
    }
    if let Some((frame, tag)) = &marks.made {
        layout_marks::dashed(painter, *frame, style.frame_stroke, style.layout, style);
        layout_marks::paint_tag(tag, *frame, painter, style);
    }
    for q in &marks.to {
        let corners = [q[0], q[1], q[2], q[3], q[0]];
        painter.extend(Shape::dashed_line(
            &corners,
            Stroke::new(style.frame_stroke, style.accent),
            style.dash.0,
            style.dash.1,
        ));
    }
    if let Some((rect, lines)) = &marks.words {
        paint_words(painter, *rect, lines, style);
    }
}

/// Publishes the words of `marks` to assistive technology under the canvas `parent`, as a
/// label; it senses no press.
pub(crate) fn publish(ui: &mut Ui, parent: Id, marks: &PreviewMarks) {
    let Some((rect, lines)) = &marks.words else {
        return;
    };
    let text = lines.join("\n");
    ui.new_child(
        UiBuilder::new()
            .max_rect(*rect)
            .accessibility_parent(parent),
    )
    .interact(*rect, parent.with("layout preview"), Sense::hover())
    .widget_info(move || WidgetInfo::labeled(Role::Label, true, &text));
}

#[cfg(test)]
mod tests {
    use egui::vec2;

    use super::*;

    /// The words stand under what they are about, over it and its name tag where there is no
    /// room under it, and in sight where there is room at neither end.
    #[test]
    fn the_words_stand_where_they_are_in_sight() {
        let clip = Rect::from_min_max(pos2(0.0, 0.0), pos2(400.0, 300.0));
        let size = vec2(180.0, 40.0);
        let about =
            |x: f32, y: f32, bottom: f32| Rect::from_min_max(pos2(x, y), pos2(x + 200.0, bottom));
        let tag = |frame: Rect| Rect::from_min_size(frame.min - vec2(0.0, 20.0), vec2(80.0, 20.0));
        for (frame, tagged, at) in [
            (about(50.0, 100.0, 200.0), true, (50.0, 208.0)),
            (about(50.0, 100.0, 280.0), true, (50.0, 32.0)),
            (about(50.0, 100.0, 280.0), false, (50.0, 52.0)),
            (about(50.0, 30.0, 280.0), true, (50.0, 260.0)),
            (about(300.0, 100.0, 200.0), true, (220.0, 208.0)),
            (about(-30.0, 100.0, 200.0), true, (0.0, 208.0)),
        ] {
            let p = words_at(frame, tagged.then(|| tag(frame)), size, clip);
            assert_eq!((p.x, p.y), at, "{frame:?}");
        }
    }
}

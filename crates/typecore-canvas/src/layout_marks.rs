//! The frames edit mode draws around layouts: a solid frame around the layout selected, with
//! its gaps and its paddings ([`crate::spacing_marks`]), a dashed one around the layout that holds
//! the element selected or under the pointer, and a thinner one around each layout outside that. A
//! frame's name tag says what the layout is, and a press on it selects the layout. The first two
//! are marked with what they have no room for ([`crate::room_marks`]) and, at the end of items that
//! are calls of one component, with the button for one more ([`crate::more_marks`]), and a grid
//! selected with the heads of its columns and its rows ([`crate::track_marks`]). An owner that shows
//! every layout of the page has the others drawn as those outside it are, and the tag of each says
//! what the tag of one selected does.
//!
//! Sizes are screen points at every zoom. The marks are drawn over the page's picture and read
//! the layout the build placed: a frame costs a walk of the layouts around one element, or of the
//! page's where all are shown, never of the document.

use egui::accesskit::Action;
use egui::{
    Color32, CornerRadius, FontId, Id, Painter, Pos2, Rect, Role, Sense, Shape, Stroke, StrokeKind,
    Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};
use typecore_draw::NodeKey;
use typecore_layout::{Axis, TrackSize};
use typecore_registry::box_edit::BoxForm;

use crate::drag_tip::DragWords;
use crate::edit::{Drag, Dragged, Edge, EditState, top_of};
use crate::hit::{Answers, Target};
use crate::more_marks::{self, MoreMark};
use crate::place::PageLayout;
use crate::room_marks::{self, RoomMark, RoomPressed};
use crate::spacing_marks::{self, GapMark, PaddingMark};
use crate::style::OverlayStyle;
use crate::track_marks::{self, Headed, TrackMarks};
use crate::transform::PageTransform;

/// The tag's text size, padding and corner radius.
const TAG_SIZE: f32 = 12.0;
const TAG_PADDING: Vec2 = vec2(8.0, 2.0);
const TAG_RADIUS: u8 = 4;
/// The space between two tags that would stand on each other.
const TAG_APART: f32 = 2.0;

/// The words of a layout's name tag and marks, which the owner names in the app's language.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LayoutLabels {
    /// What each form is called: 「가로 배치」, 「세로 배치」, 「격자 배치」, 「원문에서 정한 배치」.
    pub row: String,
    pub column: String,
    pub grid: String,
    pub source: String,
    /// What follows the name of a layout written as a group (「그룹」).
    pub group: String,
    /// What stands before the gap's value in the tag of a layout selected (「간격」).
    pub gap: String,
    /// What the gaps across and down are called where they are not one length (「가로 간격」,
    /// 「세로 간격」), and the paddings at the top, right, bottom and left (「위쪽 안쪽 여백」).
    pub gaps: [String; 2],
    pub paddings: [String; 4],
    /// How a grid selected fills its cells: as its items state (「칸 지정」), or in order
    /// (「순서대로」).
    pub by_cell: String,
    pub in_order: String,
    /// What stands before the share of the room a column or a row of a grid takes (「비율」), and
    /// what one as long as what it holds is called (「내용」).
    pub share: String,
    pub content: String,
    /// The label under an item laid out shorter than it is written (「줄어듦」), and what stands
    /// before the length the items reach past a layout (「넘침」).
    pub shrunk: String,
    pub overflow: String,
    /// What follows the value of a gap below nothing (「겹침」).
    pub overlap: String,
    /// The unit a length is written in: `per_px` of it a page px, `symbol` after the value.
    pub symbol: String,
    pub per_px: f64,
}

/// How a layout stands to what is selected or under the pointer, the weaker first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LayoutStanding {
    /// It holds the layout that holds it, or is one of the others where every layout is shown.
    Outer,
    /// It holds it, or is a group selected as an element.
    Inner,
    /// It is the one selected.
    Selected,
}

/// The marks of one layout, on the screen.
#[derive(Clone, Debug, PartialEq)]
pub struct LayoutMark {
    pub key: NodeKey,
    pub standing: LayoutStanding,
    pub frame: Rect,
    /// The name tag; none for a layout the owner named no words for, and for the layouts around
    /// the one that holds the element selected.
    pub tag: Option<LayoutTag>,
    /// The gaps of the layout selected, or of the one group selected that is a layout.
    pub gaps: Vec<GapMark>,
    /// Its paddings, each with the handle a drag changes it by.
    pub paddings: Vec<PaddingMark>,
    /// Whether a drag changes its gaps and its paddings.
    pub spaced: bool,
    /// Whether a drag moves or sizes it: its frame then shows where it was.
    pub carried: bool,
    /// The heads of the columns and the rows of the grid selected.
    pub tracks: TrackMarks,
    /// What the layout has no room for; nothing for the layouts around the one that holds the
    /// element selected, and while a drag runs.
    pub room: Vec<RoomMark>,
    /// The button that puts one more item at its end, where its items are all calls of one
    /// component; none where [`LayoutMark::room`] says nothing for how the layout stands.
    pub more: Option<MoreMark>,
}

/// A layout's name tag: the box it is drawn in and its words.
#[derive(Clone, Debug, PartialEq)]
pub struct LayoutTag {
    pub rect: Rect,
    pub text: String,
}

impl LayoutLabels {
    /// A length of `px` page px in the unit, without its sign: at most two decimals, none that
    /// says nothing.
    #[must_use]
    pub fn value(&self, px: f64) -> String {
        let text = format!("{:.2}", px * self.per_px);
        let text = text.trim_end_matches('0').trim_end_matches('.');
        match text {
            "-0" => "0".to_string(),
            text => text.to_string(),
        }
    }

    /// The value of a gap `px` page px long: the number alone, or, where the items overlap, the
    /// length and that they do (「-0.3 cm · 겹침」).
    #[must_use]
    pub fn gap_text(&self, px: f64) -> String {
        match self.value(px).starts_with('-') {
            true => format!("{} · {}", self.length(px), self.overlap),
            false => self.value(px),
        }
    }

    /// A length of `px` page px with the unit's sign (「0.74 cm」).
    #[must_use]
    pub fn length(&self, px: f64) -> String {
        format!("{} {}", self.value(px), self.symbol)
    }

    /// How long a column or a row of a grid is written to be, `px` page px long on the page: its
    /// share, its length, its part of the grid, or that it is as long as what it holds.
    #[must_use]
    pub fn track(&self, size: TrackSize, px: f64) -> String {
        let number = |v: f64| {
            let text = format!("{v:.2}");
            text.trim_end_matches('0').trim_end_matches('.').to_string()
        };
        match size {
            TrackSize::Share { parts, .. } => {
                format!("{} {}", self.share, number(parts as f64 / 10_000.0))
            }
            TrackSize::Percent(share) => format!("{}%", number(share as f64 / 10_000.0)),
            TrackSize::Content | TrackSize::Narrowest | TrackSize::Widest => self.content.clone(),
            TrackSize::Length(_) | TrackSize::Bounded => self.length(px),
        }
    }

    /// The words of the name tag of a row or a column that keeps `gap` page px between its
    /// items, and of a grid whose items take their cells `by_cell` or in order.
    #[must_use]
    pub fn detailed(&self, form: BoxForm, gap: Option<f64>, by_cell: bool) -> String {
        let more = match (form, gap) {
            (BoxForm::Row | BoxForm::Column, Some(gap)) => {
                Some(format!("{} {}", self.gap, self.length(gap)))
            }
            (BoxForm::Grid, _) if by_cell => Some(self.by_cell.clone()),
            (BoxForm::Grid, _) => Some(self.in_order.clone()),
            (BoxForm::Row | BoxForm::Column | BoxForm::Source, _) => None,
        };
        self.named(form, more.as_deref())
    }

    /// What a layout of `form` is called.
    #[must_use]
    pub fn name(&self, form: BoxForm) -> &str {
        match form {
            BoxForm::Row => &self.row,
            BoxForm::Column => &self.column,
            BoxForm::Grid => &self.grid,
            BoxForm::Source => &self.source,
        }
    }

    /// The name of a layout of `form`, followed by `more`.
    pub(crate) fn named(&self, form: BoxForm, more: Option<&str>) -> String {
        let name = self.name(form);
        match more {
            Some(more) => format!("{name} · {more}"),
            None => name.to_string(),
        }
    }

    /// The words of the tag of the layout `key` of `layout`; `details` adds what the tag of a
    /// layout selected says, and every tag where all layouts are shown.
    fn tag(&self, layout: &PageLayout, key: &NodeKey, details: bool) -> Option<String> {
        let kept = layout.layout(key)?;
        match kept.group || details {
            true => self.tag_as(layout, key, kept.form),
            false => Some(self.named(kept.form, None)),
        }
    }

    /// The words the tag of the layout `key` of `layout` has while it is selected, were it of
    /// `form`.
    #[must_use]
    pub fn tag_as(&self, layout: &PageLayout, key: &NodeKey, form: BoxForm) -> Option<String> {
        Some(match layout.layout(key)?.group {
            true => self.named(form, Some(&self.group)),
            false => self.detailed(form, layout.flow_gap(key), layout.by_cell(key)),
        })
    }
}

/// The layout the pointer is on at the page point `at`, `target` the element under it: the
/// innermost that holds the element, or the one whose frame holds a point where no element is.
pub(crate) fn hovered(
    slide: &dyn Answers,
    target: Option<&Target>,
    at: (f64, f64),
) -> Option<NodeKey> {
    let layout = slide.layout()?;
    match target {
        Some(t) => layout.around(&t.key, Some(&t.top)).first().copied(),
        None => layout.layout_at(at),
    }
    .cloned()
}

/// The layouts to draw for the selection of `edit` and the layout `hovered`, each with how it
/// stands and whether it is named, the innermost of each first; the others of the page after them
/// where `all` are shown.
fn standing(
    edit: &EditState,
    slide: &dyn Answers,
    layout: &PageLayout,
    hovered: Option<&NodeKey>,
    all: bool,
) -> Vec<(NodeKey, LayoutStanding, bool)> {
    let mut out: Vec<(NodeKey, LayoutStanding, bool)> = Vec::new();
    let mut add = |key: &NodeKey, standing: LayoutStanding, named: bool| match out
        .iter_mut()
        .find(|(k, ..)| k == key)
    {
        Some((_, was, tagged)) => {
            *was = standing.max(*was);
            *tagged |= named;
        }
        None => out.push((key.clone(), standing, named)),
    };
    let boxes = slide.boxes();
    for key in &edit.selected {
        let own = layout.layout(key);
        if let Some(kept) = own {
            let standing = match kept.group {
                true => LayoutStanding::Inner,
                false => LayoutStanding::Selected,
            };
            add(key, standing, true);
        }
        for (i, around) in layout.around(key, top_of(boxes, key)).iter().enumerate() {
            let nearest = i == 0 && own.is_none();
            let standing = match nearest {
                true => LayoutStanding::Inner,
                false => LayoutStanding::Outer,
            };
            add(around, standing, nearest);
        }
    }
    if let Some(key) = hovered.filter(|k| layout.layout(k).is_some()) {
        add(key, LayoutStanding::Inner, true);
        for around in layout.around(key, None) {
            add(around, LayoutStanding::Outer, true);
        }
    }
    if all {
        for (key, _) in layout.layouts() {
            add(key, LayoutStanding::Outer, true);
        }
    }
    out
}

/// Whether the gaps and the paddings of the layout `key` are drawn and dragged: it is the one
/// thing selected and the editor writes its form, and a group is neither turned nor mirrored, so
/// its items stand on the page as the layout placed them.
fn spaced(edit: &EditState, slide: &dyn Answers, layout: &PageLayout, key: &NodeKey) -> bool {
    let upright = slide.element(key).is_none_or(|e| {
        let f = &e.frame;
        f.rotation == 0.0 && !f.flip_h && !f.flip_v
    });
    let written = layout
        .layout(key)
        .is_some_and(|l| l.form != BoxForm::Source);
    edit.selected == [key.clone()] && written && upright
}

/// The layouts of a page that are marked beside those around the selection.
pub(crate) struct LayoutsShown<'a> {
    /// The layout under the pointer.
    pub(crate) hovered: Option<&'a NodeKey>,
    /// Whether every layout of the page is.
    pub(crate) every: bool,
    /// The words of the tags and the gaps; none draws the frames alone.
    pub(crate) labels: Option<&'a LayoutLabels>,
    /// The words of the heads of a grid's tracks.
    pub(crate) words: Option<&'a dyn DragWords>,
}

/// The marks of the layouts around the selection of `edit` and of those `shown` beside them on
/// the page read through `slide`, placed by `t` and measured and kept in sight by `painter`;
/// `dragged` is what a drag in progress would leave.
pub(crate) fn marks(
    edit: &EditState,
    slide: &dyn Answers,
    shown: &LayoutsShown<'_>,
    dragged: Option<&Dragged>,
    t: &PageTransform,
    painter: &Painter,
) -> Vec<LayoutMark> {
    let Some(layout) = slide.layout() else {
        return Vec::new();
    };
    let LayoutsShown {
        hovered,
        every: all,
        labels,
        words,
    } = *shown;
    let mut marks: Vec<LayoutMark> = Vec::new();
    for (key, standing, named) in standing(edit, slide, layout, hovered, all) {
        let Some(frame) = layout.shown_frame(&key).map(|r| t.rect_to_screen(r)) else {
            continue;
        };
        let selected = standing == LayoutStanding::Selected;
        let tag = labels.filter(|_| named).and_then(|labels| {
            let text = labels.tag(layout, &key, selected || all)?;
            // A grid's own tag leaves the edge its columns are headed on.
            let below = selected && layout.layout(&key).is_some_and(|l| l.form == BoxForm::Grid);
            let mut tag = name_tag(painter, frame, text, below);
            // Each move is to the right of a tag, so one that stands in no other's way ends it.
            let covered = |rect: Rect| {
                let mut tags = marks.iter().filter_map(|m| m.tag.as_ref());
                tags.find(|other| other.rect.intersects(rect))
            };
            while let Some(other) = covered(tag.rect) {
                let apart = other.rect.right() + TAG_APART - tag.rect.left();
                tag.rect = tag.rect.translate(vec2(apart, 0.0));
            }
            Some(tag)
        });
        let carried = dragged.is_some()
            && match &edit.drag {
                Some(Drag::Move { keys, .. }) => keys.contains(&key),
                Some(Drag::Resize { key: sized, .. }) => *sized == key,
                _ => false,
            };
        let spaced = !carried && spaced(edit, slide, layout, &key);
        // A border between two tracks takes the bands of the gaps with it.
        let bordered = matches!(dragged, Some(Dragged::Tracks(new)) if new.layout == key);
        let gaps = match labels {
            Some(_) if bordered => Vec::new(),
            Some(labels) if spaced || (selected && !carried) => {
                spacing_marks::gaps(layout, &key, labels, dragged, t)
            }
            _ => Vec::new(),
        };
        let paddings = match spaced {
            true => spacing_marks::paddings(layout, &key, labels, dragged, t),
            false => Vec::new(),
        };
        let tracks = match labels {
            Some(labels) if spaced && (dragged.is_none() || bordered) => {
                track_marks::of((layout, &key, frame), (labels, words), dragged, t, painter)
            }
            _ => TrackMarks::default(),
        };
        let near = standing > LayoutStanding::Outer && edit.drag.is_none();
        let room = match labels {
            Some(labels) if near => room_marks::of(layout, &key, labels, t, painter),
            _ => Vec::new(),
        };
        let more = words
            .filter(|_| near)
            .and_then(|words| more_marks::of(layout, &key, words, t, painter.clip_rect()));
        marks.push(LayoutMark {
            key,
            standing,
            frame,
            tag,
            gaps,
            paddings,
            spaced,
            carried,
            tracks,
            room,
            more,
        });
    }
    marks
}

/// The name tag of the words `text` for a layout drawn in `frame`, `below` it rather than over
/// it, in sight in `painter`.
pub(crate) fn name_tag(painter: &Painter, frame: Rect, text: String, below: bool) -> LayoutTag {
    let size = measured(painter, &text, TAG_SIZE) + TAG_PADDING * 2.0;
    LayoutTag {
        rect: tag_rect(frame, size, below, painter.clip_rect()),
        text,
    }
}

/// Where the tag of `size` stands for `frame`: over its top left, or under its bottom left
/// (`below` first), whichever is in sight in `clip`, else inside the frame.
fn tag_rect(frame: Rect, size: Vec2, below: bool, clip: Rect) -> Rect {
    let x = frame.left().min(clip.right() - size.x).max(clip.left());
    let over = frame.top() - size.y;
    let under = frame.bottom();
    let in_sight = |y: f32| y >= clip.top() && y + size.y <= clip.bottom();
    let places = match below {
        true => [under, over],
        false => [over, under],
    };
    let y = places
        .into_iter()
        .find(|y| in_sight(*y))
        .unwrap_or_else(|| frame.top().min(clip.bottom() - size.y).max(clip.top()));
    Rect::from_min_size(pos2(x, y), size)
}

/// The size of `text` set in one line of `size` points.
pub(crate) fn measured(painter: &Painter, text: &str, size: f32) -> Vec2 {
    painter
        .layout_no_wrap(
            text.to_string(),
            FontId::proportional(size),
            Color32::PLACEHOLDER,
        )
        .size()
}

/// The layout whose tag the screen point `p` is on: of two tags on each other, the one drawn
/// last. The edge a tag shares with the frame is the frame's, where a handle of the layout stands.
pub(crate) fn tag_at(marks: &[LayoutMark], p: Pos2) -> Option<&NodeKey> {
    let on = |r: Rect| r.contains(p) && r.top() < p.y && p.y < r.bottom();
    marks
        .iter()
        .rev()
        .find(|m| m.tag.as_ref().is_some_and(|t| on(t.rect)))
        .map(|m| &m.key)
}

/// What a press at a point finds of the marks of the layouts.
pub(crate) enum Marked {
    /// The name tag of a layout.
    Tag(NodeKey),
    /// The mark of what a layout has no room for.
    Room(RoomPressed),
    /// The button that puts one more item at the end of a layout.
    More(NodeKey),
    /// The heads of the columns and the rows of a grid.
    Headed(Headed),
    /// The handle of a padding of a layout.
    Padding(NodeKey, Edge),
    /// The band of a gap of a layout, by the axis it lies along.
    Gap(NodeKey, Axis),
}

impl Marked {
    /// What of `marks` the screen point `p` is on that stands over a handle of what is selected: a
    /// name tag, the mark of what a layout has no room for, the button at its end, or the heads
    /// of a grid.
    pub(crate) fn over(marks: &[LayoutMark], p: Pos2) -> Option<Self> {
        tag_at(marks, p)
            .map(|key| Marked::Tag(key.clone()))
            .or_else(|| room_marks::at(marks, p).map(Marked::Room))
            .or_else(|| more_marks::at(marks, p).cloned().map(Marked::More))
            .or_else(|| track_marks::at(marks, p).map(Marked::Headed))
    }

    /// What of the spacing of `marks` the screen point `p` is on: a handle of a padding before the
    /// band of a gap.
    pub(crate) fn spacing(marks: &[LayoutMark], p: Pos2) -> Option<Self> {
        spacing_marks::padding_at(marks, p)
            .map(|(key, edge)| Marked::Padding(key.clone(), edge))
            .or_else(|| {
                spacing_marks::gap_at(marks, p).map(|(key, axis)| Marked::Gap(key.clone(), axis))
            })
    }

    /// Whether the screen point `p` is on one of `marks` that stands outside its layout, or on
    /// the way to it.
    pub(crate) fn holds(marks: &[LayoutMark], p: Pos2) -> bool {
        tag_at(marks, p).is_some()
            || room_marks::near(marks, p)
            || more_marks::near(marks, p)
            || track_marks::at(marks, p).is_some()
    }
}

/// Draws `marks` in `style`, the outermost first.
pub(crate) fn paint(marks: &[LayoutMark], painter: &Painter, style: &OverlayStyle) {
    let mut order: Vec<&LayoutMark> = marks.iter().collect();
    order.sort_by_key(|m| m.standing);
    for mark in order {
        spacing_marks::paint_areas(mark, painter, style);
        let r = mark.frame;
        match mark.standing {
            LayoutStanding::Selected if mark.carried => {
                painter.rect_stroke(
                    r,
                    0.0,
                    Stroke::new(style.stroke, style.layout),
                    StrokeKind::Middle,
                );
            }
            LayoutStanding::Selected => {
                painter.rect_stroke(
                    r,
                    0.0,
                    Stroke::new(style.frame_stroke, style.layout),
                    StrokeKind::Middle,
                );
            }
            LayoutStanding::Inner => dashed(painter, r, style.frame_stroke, style.layout, style),
            LayoutStanding::Outer => dashed(
                painter,
                r,
                style.stroke,
                style.layout.gamma_multiply(style.layout_outer),
                style,
            ),
        }
        spacing_marks::paint_handles(mark, painter, style);
        track_marks::paint(&mark.tracks, painter, style);
        if let Some(tag) = &mark.tag {
            paint_tag(tag, r, painter, style);
        }
    }
    for mark in marks.iter().rev() {
        room_marks::paint(&mark.room, painter, style);
        if let Some(more) = &mark.more {
            more_marks::paint(more, painter, style);
        }
    }
}

/// Draws the name tag `tag` of a layout drawn in `frame`, its corners round away from it.
pub(crate) fn paint_tag(tag: &LayoutTag, frame: Rect, painter: &Painter, style: &OverlayStyle) {
    let (over, under) = match tag.rect.top() >= frame.bottom() {
        true => (0, TAG_RADIUS),
        false => (TAG_RADIUS, 0),
    };
    let radius = CornerRadius {
        nw: over,
        ne: over,
        sw: under,
        se: under,
    };
    painter.rect_filled(tag.rect, radius, style.layout);
    painter.text(
        tag.rect.min + TAG_PADDING,
        egui::Align2::LEFT_TOP,
        &tag.text,
        FontId::proportional(TAG_SIZE),
        Color32::WHITE,
    );
}

pub(crate) fn dashed(
    painter: &Painter,
    r: Rect,
    width: f32,
    colour: Color32,
    style: &OverlayStyle,
) {
    let corners = [
        r.left_top(),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
        r.left_top(),
    ];
    painter.extend(Shape::dashed_line(
        &corners,
        Stroke::new(width, colour),
        style.dash.0,
        style.dash.1,
    ));
}

/// The id of the node the tag of the layout `key` is read by under the canvas `parent`.
fn node(parent: Id, key: &NodeKey) -> Id {
    parent.with(("layout", key.as_str()))
}

/// Publishes the tags of `marks` to assistive technology under the canvas `parent`, each a
/// button named by its words. A node senses no press of the pointer, so the canvas keeps it.
pub(crate) fn publish(ui: &mut Ui, parent: Id, marks: &[LayoutMark]) {
    for mark in marks {
        let Some(tag) = &mark.tag else {
            continue;
        };
        let text = tag.text.clone();
        let selected = mark.standing == LayoutStanding::Selected;
        let response = ui
            .new_child(
                UiBuilder::new()
                    .max_rect(tag.rect)
                    .accessibility_parent(parent),
            )
            .interact(tag.rect, node(parent, &mark.key), Sense::hover());
        response.widget_info(move || WidgetInfo::selected(Role::Button, true, selected, &text));
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.add_action(Action::Click));
    }
}

/// The layout whose tag assistive technology pressed this frame.
pub(crate) fn asked(ui: &Ui, parent: Id, marks: &[LayoutMark]) -> Option<NodeKey> {
    marks
        .iter()
        .filter(|m| m.tag.is_some())
        .find(|m| ui.input(|i| i.has_accesskit_action_request(node(parent, &m.key), Action::Click)))
        .map(|m| m.key.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_length_is_written_with_two_decimals_and_none_that_says_nothing() {
        let labels = LayoutLabels {
            per_px: 0.5,
            ..LayoutLabels::default()
        };
        for (px, text) in [
            (0.0, "0"),
            (-0.001, "0"),
            (2.0, "1"),
            (3.0, "1.5"),
            (1.478, "0.74"),
            (20.0, "10"),
            (-3.0, "-1.5"),
        ] {
            assert_eq!(labels.value(px), text, "{px}");
        }
        let labels = LayoutLabels {
            symbol: "cm".into(),
            overlap: "overlap".into(),
            ..labels
        };
        assert_eq!(labels.gap_text(-0.6), "-0.3 cm · overlap");
        assert_eq!(labels.gap_text(-0.001), "0");
        assert_eq!(labels.gap_text(2.0), "1");
    }

    /// The tag stands over the frame's top left, a selected grid's under its bottom left, and
    /// inside the frame where neither is in sight; it never leaves what is in sight sideways.
    #[test]
    fn a_name_tag_stands_where_it_is_in_sight() {
        let clip = Rect::from_min_max(pos2(0.0, 0.0), pos2(400.0, 300.0));
        let size = vec2(80.0, 20.0);
        let framed =
            |x: f32, y: f32, bottom: f32| Rect::from_min_max(pos2(x, y), pos2(x + 200.0, bottom));
        for (frame, below, at) in [
            (framed(50.0, 100.0, 200.0), false, (50.0, 80.0)),
            (framed(50.0, 100.0, 200.0), true, (50.0, 200.0)),
            (framed(50.0, 10.0, 200.0), false, (50.0, 200.0)),
            (framed(50.0, 100.0, 290.0), true, (50.0, 80.0)),
            (framed(50.0, 10.0, 290.0), false, (50.0, 10.0)),
            (framed(350.0, 100.0, 200.0), false, (320.0, 80.0)),
            (framed(-60.0, 100.0, 200.0), false, (0.0, 80.0)),
        ] {
            let rect = tag_rect(frame, size, below, clip);
            assert_eq!((rect.left(), rect.top()), at, "{frame:?} {below}");
            assert_eq!(rect.size(), size);
        }
    }
}

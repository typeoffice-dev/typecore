//! The mark over a picture that cannot be shown.
//!
//! A picture whose part does not decode is left as a white box on the page's raster
//! ([`typecore_raster::Raster::undrawn`]); the canvas marks each such box on the screen with a
//! grey border, an icon and the host's words for it. The mark is drawn in screen points, the
//! same size at every zoom, as PowerPoint 16.114 draws it (measured at 60 % and 119 %): a
//! 1 pt border of #6D6D6D, a 14 pt icon 7 pt in from the box's top left corner, and 10.5 pt
//! black words from 27.5 pt in, on 12.5 pt lines, wrapped in the box and clipped by it.

use egui::text::LayoutJob;
use egui::{Color32, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, pos2, vec2};
use typecore_raster::Raster;

/// The border's colour and width.
const BORDER: Color32 = Color32::from_rgb(0x6D, 0x6D, 0x6D);
const BORDER_WIDTH: f32 = 1.0;
/// The icon's side and how far in from the box's top left corner it stands.
const ICON: f32 = 14.0;
const ICON_INSET: f32 = 7.0;
/// The icon's bevel: its outer and inner edges on the top and left, then on the bottom and
/// right, and its cross.
const ICON_OUTER_LIGHT: Color32 = Color32::from_rgb(0x7F, 0x7F, 0x7F);
const ICON_INNER_LIGHT: Color32 = Color32::from_rgb(0xDE, 0xDE, 0xDE);
const ICON_INNER_DARK: Color32 = Color32::from_rgb(0xCF, 0xCF, 0xCF);
const ICON_OUTER_DARK: Color32 = Color32::from_rgb(0x00, 0x00, 0x00);
const CROSS: Color32 = Color32::from_rgb(0xEB, 0x48, 0x3F);
/// The cross's arm, as a share of the icon's side, and its stroke.
const CROSS_SPAN: f32 = 0.44;
const CROSS_WIDTH: f32 = 1.5;
/// Where the words start from the box's left edge, their size and their line spacing.
const WORDS_LEFT: f32 = 27.5;
const WORDS_SIZE: f32 = 10.5;
const WORDS_LINE: f32 = 12.5;
/// What the words keep clear of the box's right edge.
const WORDS_RIGHT: f32 = 4.0;

/// The boxes of the pictures `raster` could not draw, each as a share of the raster's width
/// and height, so a picture of the page at any size shows them where they stand.
pub(crate) fn frames(raster: &Raster) -> Vec<Rect> {
    let (w, h) = (raster.width() as f32, raster.height() as f32);
    if w <= 0.0 || h <= 0.0 {
        return Vec::new();
    }
    raster
        .undrawn
        .iter()
        .map(|u| {
            let [x, y, width, height] = u.frame.map(|v| v as f32);
            Rect::from_min_size(pos2(x / w, y / h), vec2(width / w, height / h))
        })
        .collect()
}

/// Marks each of `frames` (shares of `page`, the screen rectangle the page's picture is
/// shown in) as a picture that cannot be shown, with `words` when the host gave them.
pub fn paint(painter: &Painter, page: Rect, frames: &[Rect], words: Option<&str>) {
    for frame in frames {
        let at = Rect::from_min_max(
            page.min + frame.min.to_vec2() * page.size(),
            page.min + frame.max.to_vec2() * page.size(),
        );
        let clip = painter.clip_rect().intersect(at);
        if !clip.is_positive() {
            continue;
        }
        let inside = painter.with_clip_rect(clip);
        inside.rect_stroke(
            at,
            0.0,
            Stroke::new(BORDER_WIDTH, BORDER),
            StrokeKind::Inside,
        );
        icon(&inside, at.min + vec2(ICON_INSET, ICON_INSET));
        if let Some(words) = words {
            let width = (at.width() - WORDS_LEFT - WORDS_RIGHT).max(WORDS_SIZE);
            let mut job = LayoutJob::simple(
                words.to_owned(),
                FontId::proportional(WORDS_SIZE),
                Color32::BLACK,
                width,
            );
            for section in &mut job.sections {
                section.format.line_height = Some(WORDS_LINE);
            }
            let galley = inside.layout_job(job);
            inside.galley(
                at.min + vec2(WORDS_LEFT, ICON_INSET),
                galley,
                Color32::BLACK,
            );
        }
    }
}

/// The icon with its top left corner at `min`: a bevelled white square holding a red cross.
fn icon(painter: &Painter, min: Pos2) {
    let square = Rect::from_min_size(min, vec2(ICON, ICON));
    painter.rect_filled(square, 0.0, Color32::WHITE);
    let line = |a: Pos2, b: Pos2, colour: Color32| {
        painter.line_segment([a, b], Stroke::new(1.0, colour));
    };
    let (l, t, r, b) = (square.left(), square.top(), square.right(), square.bottom());
    // Each edge is a 1 pt line centred half a point inside the square.
    line(pos2(l, t + 0.5), pos2(r, t + 0.5), ICON_OUTER_LIGHT);
    line(pos2(l + 0.5, t), pos2(l + 0.5, b), ICON_OUTER_LIGHT);
    line(
        pos2(l + 1.0, t + 1.5),
        pos2(r - 1.0, t + 1.5),
        ICON_INNER_LIGHT,
    );
    line(
        pos2(l + 1.5, t + 1.0),
        pos2(l + 1.5, b - 1.0),
        ICON_INNER_LIGHT,
    );
    line(
        pos2(l + 1.0, b - 1.5),
        pos2(r - 1.0, b - 1.5),
        ICON_INNER_DARK,
    );
    line(
        pos2(r - 1.5, t + 1.0),
        pos2(r - 1.5, b - 1.0),
        ICON_INNER_DARK,
    );
    line(pos2(l, b - 0.5), pos2(r, b - 0.5), ICON_OUTER_DARK);
    line(pos2(r - 0.5, t), pos2(r - 0.5, b), ICON_OUTER_DARK);
    let half = ICON * CROSS_SPAN / 2.0;
    let c = square.center();
    let cross = Stroke::new(CROSS_WIDTH, CROSS);
    painter.line_segment([c + vec2(-half, -half), c + vec2(half, half)], cross);
    painter.line_segment([c + vec2(-half, half), c + vec2(half, -half)], cross);
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use egui::{Context, LayerId, RawInput, Shape};
    use typecore_draw::{DisplayList, ImageData, ImageFormat, Item, Picture, Rect as PageRect};

    use super::*;

    /// A 40 by 20 page holding a picture whose file does not decode at (10, 5) to (30, 15).
    fn undecodable_page() -> DisplayList {
        let mut list = DisplayList::new(40.0, 20.0).expect("a list");
        let id = list
            .add_image(ImageData {
                format: ImageFormat::Png,
                bytes: Arc::from(vec![7u8; 64]),
                width: 10,
                height: 10,
            })
            .expect("an id");
        let picture =
            Picture::new(id, PageRect::new(10.0, 5.0, 20.0, 10.0), None).expect("a picture");
        list.items = vec![Item::Picture(picture)];
        list
    }

    /// The box of a picture that does not decode is kept as a share of the page, the same at
    /// every scale the page is drawn at.
    #[test]
    fn the_box_of_a_picture_not_drawn_is_a_share_of_the_page_at_every_scale() {
        let list = undecodable_page();
        let want = Rect::from_min_max(pos2(0.25, 0.25), pos2(0.75, 0.75));
        for scale in [1.0, 2.0, 3.5] {
            let raster = typecore_raster::render(&list, &[], scale).expect("the page is drawn");
            let got = frames(&raster);
            assert_eq!(got.len(), 1, "scale {scale}");
            assert!(
                (got[0].min - want.min).length() < 1e-3 && (got[0].max - want.max).length() < 1e-3,
                "scale {scale}: {:?}",
                got[0]
            );
        }
    }

    /// The shapes `paint` gives for `frames` over `page` with `words`, in one frame of `ctx`.
    fn painted(ctx: &Context, page: Rect, frames: &[Rect], words: Option<&str>) -> Vec<Shape> {
        let mut out = ctx.run_ui(RawInput::default(), |ui| {
            let painter = Painter::new(
                ui.ctx().clone(),
                LayerId::background(),
                Rect::from_min_size(pos2(0.0, 0.0), vec2(2000.0, 2000.0)),
            );
            paint(&painter, page, frames, words);
        });
        out.textures_delta.clear();
        out.shapes.into_iter().map(|c| c.shape).collect()
    }

    /// The mark is drawn in screen points at the box's corner, whatever size the page is
    /// shown at: the border on the box, the icon 7 points in, the words 27.5 points in.
    #[test]
    fn the_mark_stands_at_the_box_in_screen_points_at_every_zoom() {
        let ctx = Context::default();
        let frame = [Rect::from_min_max(pos2(0.25, 0.25), pos2(0.75, 0.75))];
        for page in [
            Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 200.0)),
            Rect::from_min_size(pos2(30.0, 10.0), vec2(1200.0, 600.0)),
        ] {
            let shapes = painted(&ctx, page, &frame, Some("그림을 표시할 수 없습니다."));
            let at = Rect::from_min_max(
                page.min + vec2(0.25, 0.25) * page.size(),
                page.min + vec2(0.75, 0.75) * page.size(),
            );
            let border = shapes.iter().find_map(|s| match s {
                Shape::Rect(r) if r.stroke.color == BORDER => Some(r.rect),
                _ => None,
            });
            assert_eq!(border, Some(at), "the border lies on the box");
            let icon = shapes.iter().find_map(|s| match s {
                Shape::Rect(r) if r.fill == Color32::WHITE => Some(r.rect),
                _ => None,
            });
            assert_eq!(
                icon,
                Some(Rect::from_min_size(
                    at.min + vec2(ICON_INSET, ICON_INSET),
                    vec2(ICON, ICON)
                )),
                "the icon keeps its size"
            );
            let words = shapes.iter().find_map(|s| match s {
                Shape::Text(t) => Some(t.pos),
                _ => None,
            });
            assert_eq!(words, Some(at.min + vec2(WORDS_LEFT, ICON_INSET)));
        }
    }

    /// Without the host's words the box shows its border and icon only.
    #[test]
    fn without_words_the_mark_is_the_border_and_the_icon() {
        let ctx = Context::default();
        let frame = [Rect::from_min_max(pos2(0.1, 0.1), pos2(0.9, 0.9))];
        let page = Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 300.0));
        let shapes = painted(&ctx, page, &frame, None);
        assert!(shapes.iter().any(|s| matches!(s, Shape::Rect(_))));
        assert!(!shapes.iter().any(|s| matches!(s, Shape::Text(_))));
    }
}

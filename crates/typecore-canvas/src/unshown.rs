//! The mark over a picture that cannot be shown.
//!
//! A picture whose part does not decode is left as a white box on the page's raster
//! ([`typecore_raster::Raster::undrawn`]); the canvas marks each such box on the screen with a
//! border, the host's icon (from the app's own icon set) and the host's words for it, in the
//! host's style ([`UnshownStyle`]). The mark is drawn in screen points, the same size at every
//! zoom, with the words wrapped in the box and clipped by it.

use egui::text::LayoutJob;
use egui::{Color32, FontId, Painter, Rect, Stroke, StrokeKind, TextureId, pos2, vec2};
use typecore_raster::Raster;

/// How the host draws the mark: its colours and its sizes in screen points (the look's
/// `tokens::unshown`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UnshownStyle {
    pub border: Color32,
    pub border_width: f32,
    /// The colour the icon's mask is drawn in.
    pub icon_ink: Color32,
    pub icon: f32,
    /// How far in from the box's top left corner the icon and the words stand.
    pub inset: f32,
    pub words_ink: Color32,
    pub words_left: f32,
    pub words_right: f32,
    pub words_size: f32,
    pub words_line: f32,
}

/// What the host marks a picture that cannot be shown with: its words for it, the texture of
/// its icon (a mask from the app's own icon set) and how it draws them.
#[derive(Clone, Copy, Debug)]
pub struct UnshownMark<'a> {
    pub words: &'a str,
    pub icon: Option<TextureId>,
    pub style: UnshownStyle,
}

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
/// shown in) as a picture that cannot be shown with the host's `mark`: a border, the icon and
/// the words, clipped by the box. Without a mark the boxes stay as the raster left them.
pub fn paint(painter: &Painter, page: Rect, frames: &[Rect], mark: Option<&UnshownMark<'_>>) {
    let Some(mark) = mark else {
        return;
    };
    let style = mark.style;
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
            Stroke::new(style.border_width, style.border),
            StrokeKind::Inside,
        );
        if let Some(icon) = mark.icon {
            let square = Rect::from_min_size(
                at.min + vec2(style.inset, style.inset),
                vec2(style.icon, style.icon),
            );
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            inside.image(icon, square, uv, style.icon_ink);
        }
        let width = (at.width() - style.words_left - style.words_right).max(style.words_size);
        let mut job = LayoutJob::simple(
            mark.words.to_owned(),
            FontId::proportional(style.words_size),
            style.words_ink,
            width,
        );
        for section in &mut job.sections {
            section.format.line_height = Some(style.words_line);
        }
        let galley = inside.layout_job(job);
        inside.galley(
            at.min + vec2(style.words_left, style.inset),
            galley,
            style.words_ink,
        );
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use egui::{Context, LayerId, RawInput, Shape};
    use typecore_draw::{DisplayList, ImageData, ImageFormat, Item, Picture, Rect as PageRect};

    use super::*;

    /// The texture a host's icon stands in.
    const ICON_TEXTURE: TextureId = TextureId::User(7);

    /// A host's style: PowerPoint 16.114's measured mark.
    const STYLE: UnshownStyle = UnshownStyle {
        border: Color32::from_rgb(0x6D, 0x6D, 0x6D),
        border_width: 1.0,
        icon_ink: Color32::from_rgb(0xEB, 0x48, 0x3F),
        icon: 14.0,
        inset: 7.0,
        words_ink: Color32::BLACK,
        words_left: 27.5,
        words_right: 4.0,
        words_size: 10.5,
        words_line: 12.5,
    };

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
            let mark = words.map(|words| UnshownMark {
                words,
                icon: Some(ICON_TEXTURE),
                style: STYLE,
            });
            paint(&painter, page, frames, mark.as_ref());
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
                Shape::Rect(r) if r.stroke.color == STYLE.border => Some(r.rect),
                _ => None,
            });
            assert_eq!(border, Some(at), "the border lies on the box");
            let icon = shapes.iter().find_map(|s| match s {
                Shape::Mesh(m) if m.texture_id == ICON_TEXTURE => Some(Rect::from_points(
                    &m.vertices.iter().map(|v| v.pos).collect::<Vec<_>>(),
                )),
                _ => None,
            });
            assert_eq!(
                icon,
                Some(Rect::from_min_size(
                    at.min + vec2(STYLE.inset, STYLE.inset),
                    vec2(STYLE.icon, STYLE.icon)
                )),
                "the icon keeps its size"
            );
            let words = shapes.iter().find_map(|s| match s {
                Shape::Text(t) => Some(t.pos),
                _ => None,
            });
            assert_eq!(words, Some(at.min + vec2(STYLE.words_left, STYLE.inset)));
        }
    }

    /// Without the host's mark the box stays as the raster left it.
    #[test]
    fn without_a_mark_nothing_is_drawn_over_the_box() {
        let ctx = Context::default();
        let frame = [Rect::from_min_max(pos2(0.1, 0.1), pos2(0.9, 0.9))];
        let page = Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 300.0));
        let shapes = painted(&ctx, page, &frame, None);
        assert!(
            shapes.iter().all(|s| matches!(s, Shape::Noop)),
            "{shapes:?}"
        );
    }
}

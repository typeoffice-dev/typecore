//! The crop of a picture: the parts its outline cuts off, and what edit mode answers of it.

use typecore_draw::{
    Clip, ColorMatrix, DisplayList, DrawError, EdgeMode, FillRule, Filter, FilterSpace, Group,
    ImageFormat, Input, Item, Path, Picture, Primitive, Rect,
};

use super::body::{Body, laid};
use crate::boxes::edit::FilledPicture;
use crate::boxes::shape_edit::{CropRect, PictureCrop};
use crate::effects::items_bbox;
use crate::error::RenderError;
use crate::fill::{Notes, picture::stretched_picture_box};
use crate::geometry::rect_path;
use crate::spec::PictureSpec;
use crate::spec::fill::RelRect;

/// The parts of the stretched picture `pic` that its outline cuts off, in grey, as crop mode
/// shows them; `None` for a picture with no such part to show: tiled, unread or of no size.
pub(crate) fn cut_off(
    pic: &PictureSpec,
    input: &Body<'_>,
    list: &mut DisplayList,
) -> Result<Option<Item>, RenderError> {
    if pic.tile.is_some() || pic.data.image.format == ImageFormat::Unread {
        return Ok(None);
    }
    let (w, h) = (input.frame.w, input.frame.h);
    let (x, y, across, down) = stretched_picture_box(pic.src_rect.as_ref(), pic.stretch.as_ref());
    let whole = Rect::new(x * w, y * h, across * w, down * h);
    if !whole.has_area() {
        return Ok(None);
    }
    let Some(image) = list.add_image(pic.data.image.clone()) else {
        return Ok(None);
    };
    // What the picture cannot draw is noted once, by its visible part.
    let mut noted = Notes::new();
    let whole = Picture::new(image, whole, None)?;
    let items = laid(pic, whole, input, list, &mut noted)?;
    let Some(covered) = items_bbox(&items) else {
        return Ok(None);
    };
    let outline = match input.geometry {
        Some(geometry) if !geometry.plain_rect => geometry.clip(w, h)?,
        _ => rect_path(w, h)?,
    };
    // The box the picture covers less the outline: an outline reaching past the picture adds a
    // part of the box's outside, where the picture draws nothing.
    let mut past = Path::rect(covered)?.elements().to_vec();
    past.extend_from_slice(outline.elements());
    let mut cut = Group::new(items);
    cut.filter = Some(Box::new(greyed(covered)?));
    cut.clip = Some(Clip {
        path: Path::new(past)?,
        rule: FillRule::EvenOdd,
        edges: EdgeMode::Smooth,
    });
    Ok(Some(Item::Group(cut)))
}

/// The filter that draws the cut-off parts of a picture in crop mode, over `region`: the grey
/// of each colour's luminance at 0.184 of its strength over 70 of 255, so black stands at 70
/// and white at 117, its alpha kept (measured in PowerPoint 16.114).
fn greyed(region: Rect) -> Result<Filter, DrawError> {
    const STRENGTH: f64 = 0.184;
    const BLACK: f64 = 70.0 / 255.0;
    let [r, g, b] = [0.2126, 0.7152, 0.0722].map(|share| share * STRENGTH);
    let row = [r, g, b, 0.0, BLACK];
    let mut matrix = [0.0; 20];
    for (at, value) in matrix.iter_mut().take(15).enumerate() {
        *value = row[at % 5];
    }
    matrix[18] = 1.0;
    Ok(Filter::new(
        region,
        vec![Primitive::ColorMatrix {
            input: Input::SourceGraphic,
            matrix: ColorMatrix::Matrix(Box::new(matrix)),
        }],
    )?
    .with_space(FilterSpace::Srgb))
}

/// The size of the picture `pic` in px, where it is known.
fn size_of(pic: &PictureSpec) -> Option<(f64, f64)> {
    let image = &pic.data.image;
    (image.width > 0 && image.height > 0).then(|| (f64::from(image.width), f64::from(image.height)))
}

/// The crop `pic` is drawn with, as edit mode answers it.
pub(super) fn crop_of(pic: &PictureSpec) -> PictureCrop {
    let rect = |r: Option<&RelRect>| r.map(CropRect::from).unwrap_or_default();
    PictureCrop {
        src: rect(pic.src_rect.as_ref()),
        fill: rect(pic.stretch.as_ref()),
        image: size_of(pic),
    }
}

/// How `pic` is laid on the shape it fills and the crop the crop commands take it with, as edit
/// mode answers them; no crop for a picture laid with no size.
pub(crate) fn crop_of_fill(pic: &PictureSpec) -> (FilledPicture, Option<PictureCrop>) {
    let cut = pic.src_rect.as_ref().map(CropRect::from);
    let (laid, inset) = match pic.tile.is_some() || cut.is_some_and(|c| c.written() != [0; 4]) {
        true => (FilledPicture::Fixed, None),
        false => (FilledPicture::Inset, pic.stretch.as_ref()),
    };
    let whole = stretched_picture_box(None, inset);
    (laid, PictureCrop::over(whole, size_of(pic)))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use typecore_draw::{Affine, ImageData, PathEl as DrawnEl, Point};

    use super::*;
    use crate::fill::tests::ROUND_JOINS;
    use crate::picture_data::PictureData;
    use crate::spec::FillSpec;
    use crate::transform::Frame;

    /// A picture of 100 by 50 pixels cropped by `src`, stretched into its frame.
    fn cropped(src: RelRect) -> PictureSpec {
        PictureSpec {
            data: PictureData {
                image: ImageData {
                    format: ImageFormat::Png,
                    bytes: Arc::from(&b"p"[..]),
                    width: 100,
                    height: 50,
                },
                dpi: None,
            },
            tile: None,
            src_rect: Some(src),
            stretch: Some(RelRect::default()),
            alpha: 1.0,
            rotate_with_shape: true,
            effects: None,
        }
    }

    /// The parts [`cut_off`] draws of `pic` in a frame of 200 by 100 px.
    fn cut_parts(pic: PictureSpec) -> Option<Group> {
        let spec = FillSpec::Picture(Box::new(pic.clone()));
        let input = Body {
            frame: Frame {
                x: 0.0,
                y: 0.0,
                w: 200.0,
                h: 100.0,
                rotation: 0.0,
                flip_h: false,
                flip_v: false,
            },
            spec: &spec,
            behind: &FillSpec::None,
            geometry: None,
            outline: None,
            on_axis: true,
            to_page: Affine::IDENTITY,
            stroke_scale: 1.0,
            drawing_defaults: ROUND_JOINS,
        };
        let mut list = DisplayList::new(400.0, 400.0).expect("a list");
        match cut_off(&pic, &input, &mut list).expect("drawn")? {
            Item::Group(group) => Some(group),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn the_parts_a_crop_cuts_off_are_the_whole_picture_less_the_frame() {
        // A quarter cut from the left and the right: the whole picture is 400 px wide about the
        // frame.
        let group = cut_parts(cropped(RelRect {
            left: 0.25,
            top: 0.0,
            right: 0.25,
            bottom: 0.0,
        }))
        .expect("parts");
        let whole = Rect::new(-100.0, 0.0, 400.0, 100.0);
        match group.items.as_slice() {
            [Item::Picture(p)] => {
                assert_eq!(p.dest(), whole);
                assert_eq!(p.source(), None);
            }
            other => panic!("{other:?}"),
        }
        let clip = group.clip.expect("a clip");
        assert_eq!(clip.rule, FillRule::EvenOdd);
        let moves: Vec<Point> = clip
            .path
            .elements()
            .iter()
            .filter_map(|el| match el {
                DrawnEl::MoveTo(p) => Some(*p),
                _ => None,
            })
            .collect();
        assert_eq!(moves, [Point::new(-100.0, 0.0), Point::new(0.0, 0.0)]);
    }

    #[test]
    fn an_unread_picture_shows_no_part_cut_off() {
        let mut pic = cropped(RelRect::default());
        pic.data.image.format = ImageFormat::Unread;
        assert!(cut_parts(pic).is_none());
    }

    #[test]
    fn the_parts_cut_off_stand_between_two_greys() {
        let filter = greyed(Rect::new(0.0, 0.0, 10.0, 10.0)).expect("a filter");
        let [
            Primitive::ColorMatrix {
                matrix: ColorMatrix::Matrix(m),
                ..
            },
        ] = filter.primitives()
        else {
            panic!("{filter:?}");
        };
        let drawn = |rgba: [f64; 4]| -> [f64; 4] {
            [0, 1, 2, 3].map(|row: usize| {
                let at = row * 5;
                let sum: f64 = (0..4).map(|c| m[at + c] * rgba[c]).sum();
                ((sum + m[at + 4]) * 255.0).round()
            })
        };
        assert_eq!(drawn([0.0, 0.0, 0.0, 1.0]), [70.0, 70.0, 70.0, 255.0]);
        assert_eq!(drawn([1.0, 1.0, 1.0, 1.0]), [117.0, 117.0, 117.0, 255.0]);
        assert_eq!(drawn([1.0, 0.0, 0.0, 0.5]), [80.0, 80.0, 80.0, 128.0]);
    }
}

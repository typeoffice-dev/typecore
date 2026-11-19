//! Memory: a call keeps nothing once it returns, and a picture the list
//! draws many times is decoded once in the call.

use slideglance_draw::{FaceRef, ImageData, ImageFormat, Picture, SvgOrigin};
use slideglance_font::FontFace;
use slideglance_image::{SvgFonts, SvgPicture, read_svg};

use super::path::run;
use super::picture::green_png;
use super::*;

/// How many times the operation is repeated.
const K: usize = 32;

/// An SVG picture holding text, which loads the call's faces for it.
const SVG_WITH_TEXT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"><text x="1" y="8" font-family="DejaVu Sans" font-size="8">Hi</text></svg>"##;

/// A list drawing a glyph run, one PNG `K` times and one SVG picture
/// with text twice.
fn busy_list(faces: &[Arc<FontFace>]) -> DisplayList {
    let mut l = list(Vec::new());
    let face = l
        .add_face(FaceRef {
            family: "DejaVu Sans".to_owned(),
            weight: 400,
            italic: false,
        })
        .expect("a face");
    let png = l
        .add_image(ImageData {
            format: ImageFormat::Png,
            bytes: Arc::from(green_png()),
            width: 1,
            height: 1,
        })
        .expect("an image");
    let svg = l
        .add_image(ImageData {
            format: ImageFormat::Svg(SvgOrigin::Blip),
            bytes: Arc::from(SVG_WITH_TEXT.as_bytes()),
            width: 20,
            height: 10,
        })
        .expect("an image");
    let ids: Vec<u16> = "HI"
        .chars()
        .map(|c| faces[0].glyph_index(c).map_or(0, |g| g.0))
        .collect();
    let mut items = vec![run(face, "HI", &ids)];
    for i in 0..K {
        let dest = Rect::new(i as f64, 0.0, 1.0, 1.0);
        items.push(Item::Picture(
            Picture::new(png, dest, None).expect("a picture"),
        ));
    }
    for x in [0.0, 20.0] {
        let dest = Rect::new(x, 10.0, 20.0, 10.0);
        items.push(Item::Picture(
            Picture::new(svg, dest, None).expect("a picture"),
        ));
    }
    l.items = items;
    l
}

/// The references held to the caller's faces, font file and picture bytes.
fn holders(faces: &[Arc<FontFace>], l: &DisplayList) -> Vec<usize> {
    let file = faces[0].shared_data();
    let mut counts = vec![Arc::strong_count(&faces[0]), Arc::strong_count(&file) - 1];
    counts.extend(l.images().iter().map(|i| Arc::strong_count(&i.bytes)));
    counts
}

#[test]
fn repeated_renders_keep_nothing_and_a_picture_drawn_often_is_decoded_once() {
    let faces = faces();
    let l = busy_list(&faces);
    let before = holders(&faces, &l);
    let first = render(&l, &faces, 1.0).expect("drawn");
    // The PNG and the SVG picture, each once however often drawn.
    assert_eq!(first.decoded(), 2);
    for _ in 0..K {
        let again = render(&l, &faces, 1.0).expect("drawn");
        assert_eq!(again.decoded(), 2, "nothing is taken from an earlier call");
        assert_eq!(again.premultiplied(), first.premultiplied());
    }
    assert_eq!(
        holders(&faces, &l),
        before,
        "nothing the call was handed is held"
    );
}

#[test]
fn a_callers_image_cache_decodes_a_picture_once_across_calls() {
    let faces = faces();
    let l = busy_list(&faces);
    let plain = render(&l, &faces, 1.0).expect("drawn");
    let cache = ImageCache::default();
    let first = render_cached(&l, &faces, 1.0, Some(&cache)).expect("drawn");
    // The PNG is decoded into the cache; the SVG picture is read each call.
    assert_eq!(first.decoded(), 2);
    assert!(cache.bytes() > 0);
    let again = render_cached(&l, &faces, 1.0, Some(&cache)).expect("drawn");
    assert_eq!(again.decoded(), 1, "the PNG is taken from the cache");
    assert_eq!(again.premultiplied(), plain.premultiplied());
    // The same bytes behind another address are the same picture.
    let copy = busy_list(&faces);
    let moved = render_cached(&copy, &faces, 1.0, Some(&cache)).expect("drawn");
    assert_eq!(moved.decoded(), 1);
    // A budget smaller than the picture keeps nothing.
    let none = ImageCache::new(0);
    render_cached(&l, &faces, 1.0, Some(&none)).expect("drawn");
    assert_eq!(
        render_cached(&l, &faces, 1.0, Some(&none))
            .expect("drawn")
            .decoded(),
        2
    );
}

/// `image` read as the SVG picture it holds, with no faces or `faces`.
fn svg_of(image: &ImageData, faces: &[Arc<FontFace>]) -> SvgPicture {
    let files: Vec<Arc<Vec<u8>>> = faces.iter().map(|f| f.shared_data()).collect();
    read_svg(
        &image.bytes,
        f64::from(image.width),
        f64::from(image.height),
        &SvgFonts::new(&files),
    )
    .expect("a picture")
}

/// The print raster of `image` laid by `place`, its text set in `faces`.
fn printed(image: &ImageData, faces: &[Arc<FontFace>], place: Affine) -> PrintRaster {
    print_raster(
        image,
        &svg_of(image, faces),
        faces,
        place,
        Rect::new(0.0, 0.0, 400.0, 400.0),
    )
    .expect("drawn")
    .expect("visible")
}

#[test]
fn a_filtered_svg_pictures_print_raster_is_drawn_once_across_exports() {
    let image = super::picture::spread_svg("k-repeat");
    let first = printed(&image, &[], Affine::IDENTITY);
    assert_eq!(first.raster.printed(), (1, 0));
    let held = print_raster_bytes();
    assert!(held >= 32 * 32 * 4, "the raster is kept, {held} bytes held");
    for i in 0..K {
        // An edit elsewhere leaves the picture's bytes and place as they were.
        let again = printed(&image, &[], Affine::IDENTITY);
        assert_eq!(
            again.raster.printed(),
            (0, 1),
            "export {i} reuses the raster"
        );
        assert_eq!(again.key, first.key);
        assert_eq!(again.raster.premultiplied(), first.raster.premultiplied());
    }
    // Moving the picture lays it on the grid anew.
    let moved = printed(&image, &[], Affine::translate(0.5, 0.0));
    assert_eq!(moved.raster.printed(), (1, 0));
    assert_ne!(moved.key, first.key);
}

#[test]
fn a_print_raster_is_drawn_again_for_other_faces() {
    let text = r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10" id="faces-key"><filter id="f"><feGaussianBlur stdDeviation="0.5"/></filter><g filter="url(#f)"><text x="1" y="8" font-family="DejaVu Sans" font-size="8">Hi</text></g></svg>"##;
    let image = ImageData {
        format: ImageFormat::Svg(SvgOrigin::Blip),
        bytes: Arc::from(text.as_bytes()),
        width: 20,
        height: 10,
    };
    let faces = faces();
    assert_eq!(
        printed(&image, &faces, Affine::IDENTITY).raster.printed(),
        (1, 0)
    );
    assert_eq!(
        printed(&image, &faces, Affine::IDENTITY).raster.printed(),
        (0, 1)
    );
    // Another face table (here one face more) may set the text otherwise:
    // not the raster drawn with the first.
    let more = [faces[0].clone(), faces[0].clone()];
    assert_eq!(
        printed(&image, &more, Affine::IDENTITY).raster.printed(),
        (1, 0)
    );
}

#[test]
fn a_picture_is_hashed_once_for_the_bytes_at_an_address_however_often_it_is_drawn() {
    let faces = faces();
    let l = busy_list(&faces);
    let cache = ImageCache::default();
    assert_eq!(cache.hashed(), 0);
    render_cached(&l, &faces, 1.0, Some(&cache)).expect("drawn");
    assert_eq!(cache.hashed(), 1, "the PNG, once");
    for _ in 0..K {
        render_cached(&l, &faces, 1.0, Some(&cache)).expect("drawn");
    }
    assert_eq!(cache.hashed(), 1, "drawn again, its address is known");
    // The same bytes at another address are hashed again, and are the same picture.
    let copy = busy_list(&faces);
    let moved = render_cached(&copy, &faces, 1.0, Some(&cache)).expect("drawn");
    assert_eq!(cache.hashed(), 2);
    assert_eq!(moved.decoded(), 1);
}

/// Pixels kept for a picture before any call decodes it are the ones the next call draws: the
/// picture is not decoded, its bytes not hashed again, and the call draws what decoding them
/// draws; pixels of another size are refused.
#[test]
fn a_seeded_picture_is_drawn_without_decoding_as_decoding_draws_it() {
    let faces = faces();
    let l = busy_list(&faces);
    let png = l.images()[0].clone();
    let decoded = slideglance_image::decode(&png).expect("decoded");
    let rgba = decoded.to_rgba8();
    let cache = ImageCache::default();
    assert!(matches!(
        cache.seed(&png, Vec::new()),
        Err(RasterError::Pixels { .. })
    ));
    cache.seed(&png, rgba).expect("seeded");
    assert_eq!(cache.hashed(), 1, "the seed hashed the bytes once");
    let seeded = render_cached(&l, &faces, 1.0, Some(&cache)).expect("drawn");
    assert_eq!(seeded.decoded(), 1, "only the SVG is read");
    assert_eq!(cache.hashed(), 1, "the address was known");
    let fresh = render_cached(&l, &faces, 1.0, Some(&ImageCache::default())).expect("drawn");
    assert_eq!(seeded.premultiplied(), fresh.premultiplied());
}

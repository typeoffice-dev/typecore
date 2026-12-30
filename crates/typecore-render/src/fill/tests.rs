//! Fills painted onto a path, read back from the paints they make.

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    Affine, DisplayList, Item, Paint, Path, PathEl, Pattern, Picture, Point, Rect, Spread,
};
// The product's join value is named apart from the display list's `LineJoin`.
use typecore_model::resolve::{DrawingDefaults, LineJoin as DefaultJoin};

use super::*;
use crate::picture_data::PictureData;
use crate::spec::fill::{Mirror, RelRect, Stop, TileSpec};
use crate::spec::{GradientKind, GradientSpec, PatternSpec, PictureSpec};
use crate::test_support::png;

/// A product whose unstated line joins are round.
pub const ROUND_JOINS: DrawingDefaults = DrawingDefaults {
    line_join: DefaultJoin::Round,
};

pub fn opaque(hex: &str) -> ResolvedColor {
    ResolvedColor::new(Rgb::from_hex(hex).expect("a colour"), 1.0)
}

pub fn translucent(hex: &str, alpha: f64) -> ResolvedColor {
    ResolvedColor::new(Rgb::from_hex(hex).expect("a colour"), alpha)
}

/// A linear gradient of `stops` at 0 degrees, unscaled.
pub fn gradient_of(stops: &[(f64, ResolvedColor)]) -> GradientSpec {
    GradientSpec {
        stops: stops
            .iter()
            .map(|&(position, color)| Stop { position, color })
            .collect(),
        angle: 0.0,
        scaled: false,
        kind: GradientKind::Linear,
        center: None,
        start: None,
        overlays: false,
        tile_rect: None,
        flip: Mirror::default(),
        rotate_with_shape: true,
    }
}

pub fn square(side: f64) -> Path {
    Path::rect(Rect::new(0.0, 0.0, side, side)).expect("a square")
}

fn list() -> DisplayList {
    DisplayList::new(960.0, 540.0).expect("a list")
}

/// The paint `fill` puts on `path` in a box `size` turned `rotation`.
fn painted(fill: &FillSpec, path: &Path, size: Option<(f64, f64)>, rotation: f64) -> Option<Paint> {
    let placement = Placement {
        size,
        rotation,
        ..Placement::default()
    };
    paint(fill, path, placement, &mut list(), &mut Notes::new()).expect("a paint")
}

fn pattern_of(paint: Option<Paint>) -> Box<Pattern> {
    match paint {
        Some(Paint::Pattern(p)) => p,
        other => panic!("a pattern, not {other:?}"),
    }
}

fn red_to_blue() -> GradientSpec {
    gradient_of(&[(0.0, opaque("FF0000")), (1.0, opaque("0000FF"))])
}

#[test]
fn null_fill_is_none() {
    assert_eq!(painted(&FillSpec::None, &square(10.0), None, 0.0), None);
}

#[test]
fn solid_opaque() {
    let fill = FillSpec::Solid(opaque("FF0000"));
    assert_eq!(
        painted(&fill, &square(10.0), None, 0.0),
        Some(Paint::Solid(opaque("FF0000")))
    );
}

#[test]
fn solid_with_alpha_keeps_its_alpha() {
    let fill = FillSpec::Solid(translucent("FF0000", 0.5));
    let Some(Paint::Solid(c)) = painted(&fill, &square(10.0), None, 0.0) else {
        panic!("a colour");
    };
    assert_eq!(c.alpha, 0.5);
}

#[test]
fn gradient_linear_is_laid_over_the_paths_box() {
    let mut g = red_to_blue();
    g.angle = 90.0;
    let path = Path::rect(Rect::new(10.0, 20.0, 100.0, 50.0)).expect("a box");
    let Some(Paint::Linear(lin)) = painted(&FillSpec::Gradient(g), &path, None, 0.0) else {
        panic!("a linear gradient");
    };
    // Straight down the unit square, which the transform lays over the box.
    assert_eq!((lin.start.x, lin.start.y), (0.5, 0.0));
    assert_eq!((lin.end.x, lin.end.y), (0.5, 1.0));
    assert_eq!(lin.transform.matrix(), [100.0, 0.0, 0.0, 50.0, 10.0, 20.0]);
    let colours: Vec<_> = lin.stops.as_slice().iter().map(|s| s.color.rgb).collect();
    assert_eq!(colours.first(), Some(&Rgb::new(255, 0, 0)));
    assert_eq!(colours.last(), Some(&Rgb::new(0, 0, 255)));
}

#[test]
fn gradient_radial_uses_a_radial_paint() {
    let mut g = gradient_of(&[(0.0, opaque("000000"))]);
    g.kind = GradientKind::Circle;
    g.center = Some((0.5, 0.5));
    assert!(matches!(
        painted(&FillSpec::Gradient(g), &square(10.0), None, 0.0),
        Some(Paint::Radial(_))
    ));
}

#[test]
fn a_box_with_no_area_paints_no_gradient() {
    let line = Path::new(vec![
        PathEl::MoveTo(Point::new(0.0, 5.0)),
        PathEl::LineTo(Point::new(10.0, 5.0)),
    ])
    .expect("a line");
    assert_eq!(
        painted(&FillSpec::Gradient(red_to_blue()), &line, None, 0.0),
        None
    );
}

/// A path gradient's end circle is centred on the box and round on a box
/// that is not square, and starts where the model says. Measured in
/// PowerPoint's PDF for a box 720 by 270 points: centred start, radius the
/// half diagonal; start at the corner, radius `hypot(360 + 1, 135 + 1)`
/// points; start 80% above a square box of 540 points, radius `hypot(1, 702
/// + 1)`.
#[test]
fn a_path_gradient_is_a_round_end_circle_on_the_box_centre() {
    let pt = 4.0 / 3.0;
    let draw = |start: (f64, f64), w: f64, h: f64| {
        let mut g = gradient_of(&[(0.0, opaque("000000")), (1.0, opaque("FFFFFF"))]);
        g.kind = GradientKind::Circle;
        g.center = Some(start);
        let path = Path::rect(Rect::new(0.0, 0.0, w, h)).expect("a box");
        match painted(&FillSpec::Gradient(g), &path, Some((w, h)), 0.0) {
            Some(Paint::Radial(r)) => r,
            other => panic!("a radial gradient, not {other:?}"),
        }
    };
    let (w, h) = (720.0 * pt, 270.0 * pt);
    let aspect = h / w;
    let centred = draw((0.5, 0.5), w, h);
    // Laid in units of the width and stretched back by the aspect.
    let m = centred.transform.matrix();
    assert!((m[3] - h / aspect).abs() < 1e-9, "{m:?}");
    assert!((centred.center().y - 0.5 * aspect).abs() < 1e-3);
    assert!((centred.radius() * w - libm::hypot(w / 2.0, h / 2.0)).abs() < 0.1);
    assert!((centred.focus().y - 0.5 * aspect).abs() < 1e-3);

    let corner = draw((0.0, 0.0), w, h);
    let expected = libm::hypot((360.0 + 1.0) * pt, (135.0 + 1.0) * pt);
    assert!((corner.radius() * w - expected).abs() < 0.1);
    assert!(corner.focus().x.abs() < 1e-9);

    let side = 540.0 * pt;
    let above = draw((0.5, -0.8), side, side);
    let expected = libm::hypot(pt, (702.0 + 1.0) * pt);
    assert!((above.radius() * side - expected).abs() < 0.1);
    assert!((above.focus().y + 0.8).abs() < 1e-9);
    assert!((above.center().y - 0.5).abs() < 1e-9);
}

/// A path gradient whose tile is one quarter of the box.
fn quarter_tile(flip: Mirror) -> GradientSpec {
    let mut g = gradient_of(&[(0.0, opaque("C80000")), (1.0, opaque("0000C8"))]);
    g.tile_rect = Some(Box::new(RelRect {
        left: 0.0,
        top: 0.0,
        right: 0.5,
        bottom: 0.5,
    }));
    g.flip = flip;
    g.kind = GradientKind::Circle;
    g
}

#[test]
fn a_tiled_linear_gradient_runs_across_its_tile_and_reflects() {
    // The feature document's fills/rotation: 45 degrees on the top left quarter of a
    // 160 by 100 px box, red to blue and back along the diagonal.
    let mut g = quarter_tile(Mirror { x: true, y: false });
    g.kind = GradientKind::Linear;
    g.angle = 45.0;
    let path = Path::rect(Rect::new(0.0, 0.0, 160.0, 100.0)).expect("a box");
    let Some(Paint::Linear(lin)) =
        painted(&FillSpec::Gradient(g), &path, Some((160.0, 100.0)), 0.0)
    else {
        panic!("a reflected linear gradient, not a pattern");
    };
    assert_eq!(lin.spread, Spread::Reflect);
    // The gradient's ends straddle the tile's centre, a quarter of the way
    // into the box on each axis.
    assert!((f64::midpoint(lin.start.x, lin.end.x) - 0.25).abs() < 1e-6);
    assert!((f64::midpoint(lin.start.y, lin.end.y) - 0.25).abs() < 1e-6);
}

/// A circle over a quarter of the box: it starts where the box says and ends round the quarter, drawn once
/// whatever the flip (PowerPoint 16.114, `testing/powerpoint-probes/overlay-blends`, `tile-runs`).
#[test]
fn a_circle_ends_round_its_tile_and_is_drawn_once() {
    let size = (200.0, 100.0);
    let path = Path::rect(Rect::new(0.0, 0.0, size.0, size.1)).expect("a box");
    let circle = |fill: GradientSpec, turned: f64| match painted(
        &FillSpec::Gradient(fill),
        &path,
        Some(size),
        turned,
    ) {
        Some(Paint::Radial(g)) => g,
        other => panic!("a circle, not {other:?}"),
    };
    let mut flipped = quarter_tile(Mirror { x: true, y: true });
    flipped.center = Some((0.25, 0.25));
    // In widths of the box: the quarter is a half wide and a quarter high.
    let g = circle(flipped, 0.0);
    assert!((g.center().x - 0.25).abs() < 1e-9 && (g.center().y - 0.125).abs() < 1e-9);
    assert!((g.radius() - libm::hypot(0.25, 0.125)).abs() < 1e-9);

    // The preset "from the corner": the tile holds the box in its lower right quarter.
    let mut corner = quarter_tile(Mirror::default());
    corner.center = Some((0.0, 0.0));
    corner.tile_rect = Some(Box::new(RelRect {
        left: -1.0,
        top: -1.0,
        ..RelRect::default()
    }));
    let g = circle(corner.clone(), 0.0);
    assert!(g.center().x.abs() < 1e-9 && g.center().y.abs() < 1e-9);
    assert!((g.radius() - libm::hypot(1.0, 0.5)).abs() < 1e-9);

    // One that stays upright ends round the tile of the box that covers the turned frame.
    corner.rotate_with_shape = false;
    let g = circle(corner, 90.0);
    assert!((g.radius() - libm::hypot(100.0, 200.0)).abs() < 1e-6);
}

/// Bands over a quarter of the box: past the quarter lies the last stop, and past a side the start reaches
/// the first (the same probe, letters and tall boxes).
#[test]
fn a_rectangular_path_ends_on_its_tile() {
    let path = Path::rect(Rect::new(0.0, 0.0, 200.0, 100.0)).expect("a box");
    let drawn = |start: f64| {
        let mut fill = quarter_tile(Mirror { x: true, y: false });
        fill.kind = GradientKind::Rectangle;
        fill.center = Some((start, start));
        pattern_of(painted(
            &FillSpec::Gradient(fill),
            &path,
            Some((200.0, 100.0)),
            0.0,
        ))
    };
    let solid = |item: &Item| match item {
        Item::Path(p) => match p.fill.as_ref().map(|f| &f.paint) {
            Some(Paint::Solid(c)) => Some(*c),
            _ => None,
        },
        _ => None,
    };
    let inside = drawn(0.25);
    assert_eq!(inside.tile(), Rect::new(0.0, 0.0, 200.0, 100.0));
    assert_eq!(solid(&inside.items[0]), Some(opaque("0000C8")));
    assert_eq!(inside.items.len(), 5);
    // From the quarter's corner: two bands, and the first stop over what lies past it.
    let corner = drawn(0.5);
    assert_eq!(corner.items.len(), 3);
    assert_eq!(solid(&corner.items[2]), Some(opaque("C80000")));
    let Item::Path(rest) = &corner.items[2] else {
        panic!("a box");
    };
    assert_eq!(
        tight_bounds(&rest.path),
        Rect::new(100.0, 50.0, 100.0, 50.0)
    );
}

/// A turned box whose rectangular path stays upright: the pattern lies over the box that covers the turned
/// one, and its bands are drawn from that box's own corner, as a pattern's items are.
#[test]
fn an_upright_rectangular_path_is_drawn_from_its_tiles_corner() {
    let mut fill = quarter_tile(Mirror::default());
    fill.kind = GradientKind::Rectangle;
    fill.tile_rect = None;
    fill.rotate_with_shape = false;
    let path = Path::rect(Rect::new(0.0, 0.0, 200.0, 100.0)).expect("a box");
    let pattern = pattern_of(painted(
        &FillSpec::Gradient(fill),
        &path,
        Some((200.0, 100.0)),
        90.0,
    ));
    let tile = pattern.tile();
    assert!((tile.x - 50.0).abs() < 1e-9 && (tile.y + 50.0).abs() < 1e-9);
    let bands: Vec<Rect> = pattern
        .items
        .iter()
        .map(|item| match item {
            Item::Path(band) => tight_bounds(&band.path),
            _ => panic!("a band"),
        })
        .collect();
    assert_eq!(bands.len(), 4);
    for band in bands {
        assert!(band.x > -1e-6 && band.y > -1e-6, "{band:?}");
        assert!(band.x + band.width < tile.width + 1e-6, "{band:?}");
        assert!(band.y + band.height < tile.height + 1e-6, "{band:?}");
    }
}

fn picture(tile: Option<TileSpec>, alpha: f64) -> FillSpec {
    FillSpec::Picture(Box::new(PictureSpec {
        data: PictureData::read(&png(2, 2, 8, 3, None)).expect("a PNG"),
        tile,
        src_rect: None,
        stretch: None,
        alpha,
        rotate_with_shape: true,
        effects: None,
    }))
}

fn pictures(pattern: &Pattern) -> Vec<Picture> {
    let mut out = Vec::new();
    for item in &pattern.items {
        let _ = item.visit(&mut |i| {
            if let Item::Picture(p) = i {
                out.push(p.clone());
            }
            Ok(())
        });
    }
    out
}

#[test]
fn a_stretched_picture_is_a_pattern_of_the_unit_box() {
    let path = Path::rect(Rect::new(5.0, 5.0, 40.0, 20.0)).expect("a box");
    let pattern = pattern_of(painted(&picture(None, 1.0), &path, None, 0.0));
    assert_eq!(pattern.tile(), Rect::new(0.0, 0.0, 1.0, 1.0));
    assert_eq!(pattern.transform.matrix(), [40.0, 0.0, 0.0, 20.0, 5.0, 5.0]);
    let drawn = pictures(&pattern);
    assert_eq!(drawn.len(), 1);
    assert_eq!(drawn[0].dest(), Rect::new(0.0, 0.0, 1.0, 1.0));
    assert_eq!(drawn[0].opacity.get(), 1.0);
}

#[test]
fn a_picture_fills_alpha_fades_the_picture() {
    // `a:blip a:alphaModFix amt="5000"`: the picture at 5 %.
    let pattern = pattern_of(painted(&picture(None, 0.05), &square(10.0), None, 0.0));
    assert_eq!(pictures(&pattern)[0].opacity.get(), 0.05);
}

fn tile(sx: f64, sy: f64, flip: Mirror, align: (f64, f64)) -> TileSpec {
    TileSpec {
        tx: 0.0,
        ty: 0.0,
        sx,
        sy,
        flip,
        align,
    }
}

/// A path that is the whole of its shape is filled as a shape of its size is, wherever it stands: a
/// gradient at its true angle, a true circle, rectangles about the point the gradient states and tiles at
/// the picture's own size, all laid over the path's own box.
#[test]
fn a_path_that_is_its_whole_shape_is_filled_as_a_shape_of_its_size() {
    let (w, h) = (80.0, 20.0);
    let path_of = |kind: GradientKind, center: Option<(f64, f64)>| {
        let mut g = red_to_blue();
        (g.kind, g.center) = (kind, center);
        FillSpec::Gradient(g)
    };
    let mut slanted = red_to_blue();
    slanted.angle = 45.0;
    let tiled = |align: (f64, f64)| {
        let tile = tile(3.0, 6.0, Mirror { x: true, y: false }, align);
        picture(Some(tile), 1.0)
    };
    for fill in [
        FillSpec::Gradient(slanted),
        path_of(GradientKind::Circle, Some((0.5, 0.5))),
        path_of(GradientKind::Circle, Some((0.0, 1.0))),
        path_of(GradientKind::Rectangle, Some((0.5, 0.5))),
        tiled((0.0, 0.0)),
        tiled((1.0, 1.0)),
    ] {
        let at_origin = Path::rect(Rect::new(0.0, 0.0, w, h)).expect("a box");
        let away = Path::rect(Rect::new(30.0, 40.0, w, h)).expect("a box");
        let shape = painted(&fill, &at_origin, Some((w, h)), 0.0).expect("a paint");
        let alone = painted(&fill, &away, None, 0.0).expect("a paint");
        assert_eq!(
            alone,
            moved(shape, Affine::translate(30.0, 40.0)),
            "{fill:?}"
        );
    }
}

/// A tile far larger than the path is laid once at its own size.
#[test]
fn a_tile_larger_than_the_path_shows_its_first_copy() {
    let fill = picture(Some(tile(1.0e6, 1.0e6, Mirror::default(), (0.0, 0.0))), 1.0);
    let path = Path::rect(Rect::new(30.0, 40.0, 10.0, 10.0)).expect("a box");
    let pattern = pattern_of(painted(&fill, &path, None, 0.0));
    let drawn = pictures(&pattern);
    assert_eq!(drawn.len(), 1);
    // A 2 px picture that states no resolution is 1.33 px at 144 dpi.
    let side = 1.0e6 * 2.0 / 1.5;
    let dest = drawn[0].dest();
    assert!((dest.width - side).abs() < 1e-3 && (dest.height - side).abs() < 1e-3);
    let tile = pattern.tile();
    let corner = Point::new(tile.x + dest.x, tile.y + dest.y);
    let corner = pattern.transform.apply(corner);
    assert!((corner.x - 30.0).abs() < 1e-6 && (corner.y - 40.0).abs() < 1e-6);
}

#[test]
fn a_picture_tile_takes_the_pictures_own_size_scaled() {
    // A 2 px picture with no stated resolution is 1.33 px at 144 dpi; at
    // 75 % by 50 %, centred on a 300 by 200 px box and mirrored both ways,
    // as slide 42 of the effects probe lays a 64 px one.
    let fill = picture(
        Some(tile(0.75, 0.5, Mirror { x: true, y: true }, (0.5, 0.5))),
        1.0,
    );
    let path = Path::rect(Rect::new(0.0, 0.0, 300.0, 200.0)).expect("a box");
    let pattern = pattern_of(painted(&fill, &path, Some((300.0, 200.0)), 0.0));
    let t = pattern.tile();
    assert_eq!((t.x, t.y, t.width), (149.5, 99.66666666666667, 2.0));
    assert_eq!(pictures(&pattern).len(), 4);
}

/// The tiles are aligned in the box the placement names, so that those of the boxes inside it make
/// one grid.
#[test]
fn a_picture_tile_is_aligned_in_the_box_it_is_laid_in() {
    let within = Rect::new(-97.0, -41.0, 300.0, 200.0);
    let laid = |align: (f64, f64), tiled_in: Option<Rect>| {
        let fill = picture(Some(tile(3.0, 6.0, Mirror::default(), align)), 1.0);
        let placement = Placement {
            size: Some((60.0, 50.0)),
            tiled_in,
            ..Placement::default()
        };
        let path = Path::rect(Rect::new(0.0, 0.0, 60.0, 50.0)).expect("a box");
        let paint = paint(&fill, &path, placement, &mut list(), &mut Notes::new());
        pattern_of(paint.expect("a paint")).tile()
    };
    for align in [(0.0, 0.0), (0.5, 0.5), (1.0, 1.0)] {
        // A 2 px picture tiles in 1.33 px at its own size: here in 4 by 8 px.
        let (own, moved) = (laid(align, None), laid(align, Some(within)));
        assert_eq!((moved.width, moved.height), (4.0, 8.0));
        let from = |own: Rect, (x, y, w, h): (f64, f64, f64, f64)| {
            let stands = (x + align.0 * (w - 4.0), y + align.1 * (h - 8.0));
            let steps = [(own.x - stands.0) / 4.0, (own.y - stands.1) / 8.0];
            steps.iter().all(|s| (s - s.round()).abs() < 1e-9)
        };
        assert!(from(own, (0.0, 0.0, 60.0, 50.0)), "{align:?} {own:?}");
        assert!(
            from(moved, (-97.0, -41.0, 300.0, 200.0)),
            "{align:?} {moved:?}"
        );
    }
}

#[test]
fn pattern_known_preset_is_cells_laid_in_points() {
    let fill = FillSpec::Pattern(PatternSpec {
        preset: "ltHorz".to_owned(),
        foreground: opaque("000000"),
        background: opaque("FFFFFF"),
    });
    let pattern = pattern_of(painted(&fill, &square(10.0), None, 0.0));
    let m = pattern.transform.matrix();
    assert!((m[0] - 4.0 / 3.0).abs() < 1e-9 && (m[3] - 4.0 / 3.0).abs() < 1e-9);
    assert_eq!(pattern.tile(), Rect::new(0.0, 0.0, 24.0, 24.0));
}

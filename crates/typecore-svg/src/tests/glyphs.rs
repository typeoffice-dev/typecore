//! Glyph runs: the outlines of their glyphs, drawn from the faces handed in.

use typecore_font::FontFace;

use super::*;

/// The repository's DejaVu Sans, the face the VRT draws text in.
fn dejavu() -> Arc<FontFace> {
    let bytes = include_bytes!("../../../../testing/fixtures/fonts/DejaVuSans.ttf");
    Arc::new(FontFace::from_bytes(bytes.to_vec(), 0).expect("DejaVu Sans parses"))
}

/// A list holding one run of `text` in DejaVu Sans, each character's glyph
/// `step` px after the last and turned by `rotate`.
fn run_of(text: &str, step: f64, rotate: f64, face: &FontFace) -> DisplayList {
    let mut list = DisplayList::new(100.0, 50.0).expect("a list");
    let id = list
        .add_face(FaceRef {
            family: "DejaVu Sans".to_owned(),
            weight: 400,
            italic: false,
        })
        .expect("a face");
    let glyphs = text
        .chars()
        .enumerate()
        .map(|(i, ch)| Glyph {
            id: face.glyph_index(ch).map_or(0, |g| g.0),
            cluster: i,
            x: i as f64 * step,
            y: 0.0,
            advance: step,
            rotate,
        })
        .collect();
    let mut run =
        GlyphRun::new(id, 20.0, Point::new(10.0, 30.0), text.to_owned(), glyphs).expect("a run");
    run.fill = Some(solid("FF0000"));
    list.items = vec![Item::Glyphs(run)];
    list
}

/// The x and y extents of a path's data, read back.
fn extent(d: &str) -> (f64, f64, f64, f64) {
    let numbers: Vec<f64> = d
        .split(|c: char| c.is_ascii_alphabetic() || c == ' ')
        .filter_map(|n| n.parse().ok())
        .collect();
    let xs = numbers.iter().step_by(2);
    let ys = numbers.iter().skip(1).step_by(2);
    let (min_x, max_x) = xs.fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
    let (min_y, max_y) = ys.fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
    (min_x, max_x, min_y, max_y)
}

#[test]
fn a_run_is_one_path_of_its_glyphs_outlines_carrying_its_text() {
    let face = dejavu();
    let svg = write_svg(&run_of("Hi", 12.0, 0.0, &face), &[face], &Names).expect("written");
    let doc = Document::parse(&svg).expect("parsed");
    let path = only(&doc, "path");
    assert_eq!(path.attribute("aria-label"), Some("Hi"));
    assert_eq!(path.attribute("fill"), Some("#FF0000"));
    let d = path.attribute("d").expect("path data");
    assert!(d.starts_with('M'), "{d}");
    // The H stands on the baseline at 30 from the origin at 10, and the
    // i's outline lies 12 px after it.
    let (min_x, max_x, min_y, max_y) = extent(d);
    assert!((10.0..13.0).contains(&min_x), "{min_x}");
    assert!(max_x > 22.0 && max_x < 30.0, "{max_x}");
    assert!((max_y - 30.0).abs() < 0.01, "{max_y}");
    assert!(min_y < 30.0 - 12.0, "{min_y}");
}

#[test]
fn a_turned_glyph_is_outlined_turned_about_its_origin() {
    let face = dejavu();
    let upright =
        write_svg(&run_of("H", 0.0, 0.0, &face), &[Arc::clone(&face)], &Names).expect("written");
    let turned = write_svg(&run_of("H", 0.0, 90.0, &face), &[face], &Names).expect("written");
    let d = |svg: &str| {
        let doc = Document::parse(svg).expect("parsed");
        only(&doc, "path").attribute("d").expect("data").to_owned()
    };
    let (ux0, ux1, uy0, uy1) = extent(&d(&upright));
    let (tx0, tx1, ty0, ty1) = extent(&d(&turned));
    // A quarter turn clockwise about the origin (10, 30): the H's height
    // above the baseline now runs right of the origin, and its width down
    // from it.
    assert!(((ux1 - ux0) - (ty1 - ty0)).abs() < 0.05);
    assert!(((uy1 - uy0) - (tx1 - tx0)).abs() < 0.05);
    assert!(tx0 >= 10.0 - 0.01 && tx1 > 20.0, "{tx0} {tx1}");
    assert!(ty0 >= 30.0 - 0.01, "{ty0}");
}

#[test]
fn a_space_draws_no_path() {
    let face = dejavu();
    let svg = write_svg(&run_of(" ", 6.0, 0.0, &face), &[face], &Names).expect("written");
    let doc = Document::parse(&svg).expect("parsed");
    assert!(elements(&doc, "path").is_empty());
}

#[test]
fn a_run_naming_a_face_nobody_gave_is_refused() {
    let face = dejavu();
    assert_eq!(
        write_svg(&run_of("H", 0.0, 0.0, &face), &[], &Names),
        Err(SvgError::NoFace(0))
    );
}

#[test]
fn a_linked_run_is_wrapped_in_its_link() {
    let face = dejavu();
    let mut list = run_of("H", 0.0, 0.0, &face);
    if let Some(Item::Glyphs(run)) = list.items.first_mut() {
        run.link = Some(Link::Url("https://example.com".into()));
    }
    let svg = write_svg(&list, &[face], &Names).expect("written");
    let doc = Document::parse(&svg).expect("parsed");
    let path = only(&doc, "path");
    assert_eq!(
        path.parent_element().and_then(|a| a.attribute("href")),
        Some("https://example.com")
    );
}

/// The line round letters is at least a px wide, however thin it states itself, and the stroke that
/// emboldens a face as wide as it states.
#[test]
fn a_line_round_letters_is_at_least_a_px_wide() {
    let face = dejavu();
    let width = |width: f64, coverage: Coverage| {
        let mut list = run_of("H", 12.0, 0.0, &face);
        let Item::Glyphs(run) = &mut list.items[0] else {
            panic!("a run");
        };
        let mut stroke = Stroke::new(Paint::Solid(color("0000FF", 1.0)), width).expect("a stroke");
        stroke.coverage = coverage;
        run.stroke = Some(stroke);
        let svg = write_svg(&list, std::slice::from_ref(&face), &Names).expect("written");
        let doc = Document::parse(&svg).expect("parsed");
        only(&doc, "path")
            .attribute("stroke-width")
            .map(str::to_owned)
    };
    assert_eq!(width(0.0, Coverage::Eighths).as_deref(), Some("1"));
    assert_eq!(width(0.05, Coverage::Eighths).as_deref(), Some("1"));
    assert_eq!(width(2.5, Coverage::Eighths).as_deref(), Some("2.5"));
    assert_eq!(width(0.3, Coverage::Area).as_deref(), Some("0.3"));
    assert_eq!(width(0.0, Coverage::Area), None);
}

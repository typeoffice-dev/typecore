//! The text layer: one invisible text object per glyph run, each glyph's
//! text standing where its outline was drawn, read back out of the file by
//! interpreting the page's content stream.

mod common;

use std::sync::Arc;

use slideglance_draw::{
    Affine, DisplayList, Fill, FillRule, GlyphRun, GradientStop, Group, Item, LinearGradient,
    Paint, Point, Spread, Stops,
};
use slideglance_font::FontFace;
use slideglance_pdf::{PdfOptions, PdfPage, export};
use slideglance_pdf_inspect::{
    Item as TextItem, Token, object_with, objects, page_stream, read_glyphs, shown_text,
    text_objects, to_unicode, tokens, widths,
};

use common::{color, dejavu, run, slide};

/// What two placements may differ by, in px: far below the 0.01 pt the
/// writer's operands carry at slide sizes.
const EPSILON: f64 = 0.01;

fn export_runs(list: &DisplayList, faces: &[Arc<FontFace>]) -> slideglance_pdf::PdfOutput {
    export(&[PdfPage::new(list, faces)], &PdfOptions::default()).expect("export")
}

/// Every glyph's origin on the page, in px, where `runs` drew it under `at`.
fn drawn_origins(runs: &[&GlyphRun], at: Affine) -> Vec<(f64, f64)> {
    runs.iter()
        .flat_map(|run| {
            let o = run.origin();
            run.glyphs()
                .iter()
                .map(move |g| at.apply(Point::new(o.x + g.x, o.y + g.y)))
                .map(|p| (p.x, p.y))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Every glyph the page shows: its origin in px and its text.
fn shown(pdf: &[u8]) -> Vec<(f64, f64, String, bool)> {
    let pages = read_glyphs(pdf).expect("the page's glyphs");
    pages[0]
        .glyphs
        .iter()
        .map(|g| (g.x_px, g.y_px, g.text.clone(), g.invisible))
        .collect()
}

fn assert_origins(read: &[(f64, f64, String, bool)], drawn: &[(f64, f64)]) {
    assert_eq!(read.len(), drawn.len(), "one shown glyph per drawn glyph");
    for (i, ((x, y, _, invisible), (dx, dy))) in read.iter().zip(drawn).enumerate() {
        assert!(*invisible, "glyph {i} is shown in mode 3");
        assert!(
            (x - dx).abs() < EPSILON && (y - dy).abs() < EPSILON,
            "glyph {i}: the text stands at {x}, {y}, its outline at {dx}, {dy}"
        );
    }
}

#[test]
fn a_horizontal_runs_text_stands_on_its_outline() {
    let face = dejavu();
    let mut list = slide(Vec::new());
    let wavering = run(&mut list, &face, "Wavering", 32.0, Point::new(100.0, 200.0));
    list.items = vec![Item::Glyphs(wavering.clone())];
    let out = export_runs(&list, &[face]);
    assert!(out.undrawn.is_empty(), "{:?}", out.undrawn);
    let objects = objects(&out.pdf);
    assert_eq!(
        text_objects(&page_stream(&objects)).len(),
        1,
        "one run, one text object"
    );
    let read = shown(&out.pdf);
    assert_origins(&read, &drawn_origins(&[&wavering], Affine::IDENTITY));
    let text: String = read.iter().map(|g| g.2.as_str()).collect();
    assert_eq!(text, "Wavering");
}

/// A run drawn as shapes only (a body stating `forceAA`) draws its outlines and leaves no text
/// to select, as PowerPoint 16.114's PDF does (`testing/powerpoint-probes/text-gaps`,
/// `wordart-flags`).
#[test]
fn a_run_drawn_as_shapes_keeps_no_text() {
    let face = dejavu();
    let mut list = slide(Vec::new());
    let mut shapes = run(&mut list, &face, "Shapes", 32.0, Point::new(100.0, 200.0));
    shapes.text_layer = false;
    list.items = vec![Item::Glyphs(shapes)];
    let out = export_runs(&list, &[face]);
    let objects = objects(&out.pdf);
    let stream = page_stream(&objects);
    assert!(text_objects(&stream).is_empty(), "no text object");
    let filled = tokens(&stream)
        .into_iter()
        .any(|t| matches!(t, Token::Op(ref op) if op == "f" || op == "f*"));
    assert!(filled, "the outlines are filled");
}

#[test]
fn every_text_layer_glyph_stands_at_its_outlines_origin() {
    // A run inside a scaled and moved group, glyphs lifted off the line
    // (a superscript) and tightened past their widths: every placement
    // the walk and the TJ adjustments carry.
    let face = dejavu();
    let mut list = slide(Vec::new());
    let mut body = run(&mut list, &face, "x2 y", 24.0, Point::new(10.0, 40.0));
    let mut glyphs = body.glyphs().to_vec();
    glyphs[1].y = -8.0;
    glyphs[3].x -= 6.0;
    let mut lifted = GlyphRun::new(
        body.face(),
        24.0,
        body.origin(),
        body.text().to_owned(),
        glyphs,
    )
    .expect("a run");
    lifted.fill = body.fill.take();
    let mut group = Group::new(vec![Item::Glyphs(lifted.clone())]);
    group.transform = Affine::translate(50.0, 60.0).then(Affine::scale(1.5, 1.5));
    list.items = vec![Item::Group(group.clone())];
    let out = export_runs(&list, &[face]);
    assert!(out.undrawn.is_empty(), "{:?}", out.undrawn);
    assert_origins(
        &shown(&out.pdf),
        &drawn_origins(&[&lifted], group.transform),
    );
}

#[test]
fn a_turned_glyphs_text_stands_on_its_turned_outline() {
    // Glyphs set along a curve (a warped body) or upright in a vertical
    // line carry their own turn about their origin.
    let face = dejavu();
    let mut list = slide(Vec::new());
    let base = run(&mut list, &face, "Arch", 24.0, Point::new(200.0, 200.0));
    let mut glyphs = base.glyphs().to_vec();
    for (i, glyph) in glyphs.iter_mut().enumerate() {
        glyph.rotate = -30.0 + 20.0 * i as f64;
        glyph.y = -(i as f64) * 3.0;
    }
    let mut turned = GlyphRun::new(
        base.face(),
        24.0,
        base.origin(),
        base.text().to_owned(),
        glyphs,
    )
    .expect("a run");
    turned.fill = base.fill.clone();
    list.items = vec![Item::Glyphs(turned.clone())];
    let out = export_runs(&list, &[face]);
    let read = shown(&out.pdf);
    assert_origins(&read, &drawn_origins(&[&turned], Affine::IDENTITY));
    // Each turned glyph starts a text matrix of its own, turned with it.
    let objects = objects(&out.pdf);
    let content = String::from_utf8_lossy(&page_stream(&objects)).into_owned();
    assert_eq!(content.matches(" Tm\n").count(), 4, "{content}");
}

#[test]
fn every_run_is_one_invisible_text_object_naming_its_font() {
    let face = dejavu();
    let mut list = slide(Vec::new());
    let first = run(&mut list, &face, "Two", 18.0, Point::new(10.0, 30.0));
    let second = run(&mut list, &face, "words", 18.0, Point::new(10.0, 60.0));
    list.items = vec![Item::Glyphs(first), Item::Glyphs(second)];
    let out = export_runs(&list, &[face]);
    let objects = objects(&out.pdf);
    let content = page_stream(&objects);
    let texts = text_objects(&content);
    assert_eq!(texts.len(), 2);
    for object in &texts {
        assert!(object.invisible, "every run is shown in mode 3");
        assert!(object.font.starts_with('F'), "{object:?}");
        assert!(object.size > 0.0);
        assert_ne!(object.tm, [0.0; 6], "a run states its text matrix");
        assert!(
            object
                .items
                .iter()
                .any(|item| matches!(item, TextItem::Show(_))),
            "{object:?}"
        );
    }
    let type0 = object_with(&objects, "/Type0");
    assert!(type0.dict.contains("/Identity-H"), "{}", type0.dict);
    assert!(type0.dict.contains("/ToUnicode"), "{}", type0.dict);
    // The text is written after the page's own drawing, under the page's
    // flip and nothing else: what the walk pushed, the walk popped.
    let stream = tokens(&content);
    let mut depth = 0i32;
    for token in &stream {
        match token {
            Token::Op(op) if op == "q" => depth += 1,
            Token::Op(op) if op == "Q" => depth -= 1,
            Token::Op(op) if op == "BT" => assert_eq!(depth, 1, "a run opens inside its own q"),
            _ => {}
        }
    }
    assert_eq!(depth, 0, "every q is closed");
}

/// The embedded font program, parsed.
fn embedded_face(objects: &[slideglance_pdf_inspect::Object]) -> ttf_parser::Face<'static> {
    let program = object_with(objects, "/Length1");
    let bytes: &'static [u8] = Box::leak(
        program
            .stream
            .clone()
            .expect("a font program stream")
            .into_boxed_slice(),
    );
    ttf_parser::Face::parse(bytes, 0).expect("the embedded subset parses")
}

#[test]
fn the_embedded_face_holds_the_glyphs_the_document_showed() {
    let face = dejavu();
    let mut list = slide(Vec::new());
    let aba = run(&mut list, &face, "aba", 18.0, Point::new(10.0, 30.0));
    list.items = vec![Item::Glyphs(aba)];
    let out = export_runs(&list, &[face]);
    let objects = objects(&out.pdf);
    let subset = embedded_face(&objects);
    assert_eq!(subset.number_of_glyphs(), 3, "a, b and .notdef");
    let widths = widths(&objects);
    assert_eq!(widths.len(), usize::from(subset.number_of_glyphs()));
    let upem = f64::from(subset.units_per_em());
    for (cid, width) in &widths {
        let hmtx = subset
            .glyph_hor_advance(ttf_parser::GlyphId(*cid))
            .map_or(0.0, f64::from);
        assert!(
            (width - hmtx * 1000.0 / upem).abs() < 0.5,
            "CID {cid}: /W says {width} and the subset's hmtx says {hmtx}"
        );
    }
}

#[test]
fn the_to_unicode_map_reads_the_runs_text_back() {
    let face = dejavu();
    let mut list = slide(Vec::new());
    let wavering = run(&mut list, &face, "Wavering", 18.0, Point::new(10.0, 30.0));
    list.items = vec![Item::Glyphs(wavering)];
    let out = export_runs(&list, &[face]);
    let objects = objects(&out.pdf);
    let cmap = objects
        .iter()
        .filter_map(|object| object.stream.as_ref())
        .find(|stream| stream.starts_with(b"/CIDInit"))
        .map(|stream| String::from_utf8_lossy(stream).into_owned())
        .expect("a ToUnicode map");
    let map = to_unicode(&cmap);
    let texts = text_objects(&page_stream(&objects));
    assert_eq!(shown_text(&texts, &map), "Wavering");
}

#[test]
fn a_character_no_face_carries_states_its_own_text() {
    // DejaVu Sans has no Hangul: the shaper gave glyph 0 for each.
    let face = dejavu();
    let mut list = slide(Vec::new());
    let mixed = run(&mut list, &face, "a한b", 18.0, Point::new(10.0, 30.0));
    assert_eq!(mixed.glyphs()[1].id, 0, ".notdef for the Hangul syllable");
    list.items = vec![Item::Glyphs(mixed)];
    let out = export_runs(&list, &[face]);
    let objects = objects(&out.pdf);
    let texts = text_objects(&page_stream(&objects));
    assert_eq!(texts[0].actual_text, vec!["한".to_owned()]);
    let read: String = shown(&out.pdf).iter().map(|g| g.2.as_str()).collect();
    assert_eq!(read, "a한b");
}

#[test]
fn the_same_pages_twice_are_byte_identical() {
    let face = dejavu();
    let mut list = slide(Vec::new());
    let words = run(&mut list, &face, "Same bytes", 20.0, Point::new(10.0, 30.0));
    list.items = vec![Item::Glyphs(words)];
    let faces = [face];
    let pages = [PdfPage::new(&list, &faces), PdfPage::new(&list, &faces)];
    let a = export(&pages, &PdfOptions::default()).expect("export");
    let b = export(&pages, &PdfOptions::default()).expect("export");
    assert_eq!(a.pdf, b.pdf);
}

fn fallback_face() -> Arc<FontFace> {
    let bytes =
        include_bytes!("../../../testing/fixtures/fonts/SlideglanceTest-FallbackA.ttf").to_vec();
    Arc::new(FontFace::from_bytes(bytes, 0).expect("the fallback face parses"))
}

#[test]
fn a_run_in_a_second_face_is_embedded_from_that_face() {
    // The renderer draws a character the first face lacks as a run of its
    // own in the face that carries it; each face is embedded once.
    let first = dejavu();
    let second = fallback_face();
    let ch = (0x20u32..0x3000)
        .filter_map(char::from_u32)
        .find(|c| !c.is_whitespace() && second.glyph_index(*c).is_some())
        .expect("a character the fallback face carries");
    let mut list = slide(Vec::new());
    let latin = run(&mut list, &first, "ab", 18.0, Point::new(10.0, 30.0));
    let id = list
        .add_face(slideglance_draw::FaceRef {
            family: "SlideglanceTest FallbackA".to_owned(),
            weight: 400,
            italic: false,
        })
        .expect("a face id");
    let mut other = run(
        &mut list,
        &second,
        &ch.to_string(),
        18.0,
        Point::new(40.0, 30.0),
    );
    let glyphs = other.glyphs().to_vec();
    let mut moved =
        GlyphRun::new(id, 18.0, other.origin(), other.text().to_owned(), glyphs).expect("a run");
    moved.fill = other.fill.take();
    list.items = vec![Item::Glyphs(latin), Item::Glyphs(moved)];
    let out = export_runs(&list, &[first, second]);
    assert!(out.undrawn.is_empty(), "{:?}", out.undrawn);
    let objects = objects(&out.pdf);
    assert_eq!(
        objects.iter().filter(|o| o.dict.contains("/Type0")).count(),
        2,
        "one font per face"
    );
    let read: String = shown(&out.pdf).iter().map(|g| g.2.as_str()).collect();
    assert_eq!(read, format!("ab{ch}"));
}

#[test]
fn a_run_tightened_past_its_widths_stacks_its_characters_in_both_layers() {
    let face = dejavu();
    let mut list = slide(Vec::new());
    let base = run(&mut list, &face, "iii", 30.0, Point::new(100.0, 100.0));
    let mut glyphs = base.glyphs().to_vec();
    for (i, glyph) in glyphs.iter_mut().enumerate() {
        glyph.x = i as f64 * 1.0;
    }
    let mut tight = GlyphRun::new(
        base.face(),
        30.0,
        base.origin(),
        base.text().to_owned(),
        glyphs,
    )
    .expect("a run");
    tight.fill = base.fill.clone();
    list.items = vec![Item::Glyphs(tight.clone())];
    let out = export_runs(&list, &[face]);
    assert_origins(
        &shown(&out.pdf),
        &drawn_origins(&[&tight], Affine::IDENTITY),
    );
}

#[test]
fn a_gradient_run_is_a_shading_under_its_text() {
    let face = dejavu();
    let mut list = slide(Vec::new());
    let mut word = run(&mut list, &face, "Shade", 40.0, Point::new(100.0, 100.0));
    word.fill = Some(Fill {
        paint: Paint::Linear(Box::new(LinearGradient {
            start: Point::new(100.0, 0.0),
            end: Point::new(250.0, 0.0),
            stops: Stops::new(vec![
                GradientStop {
                    offset: 0.0,
                    color: color("FF0000", 1.0),
                },
                GradientStop {
                    offset: 1.0,
                    color: color("0000FF", 1.0),
                },
            ])
            .expect("stops"),
            spread: Spread::Pad,
            transform: Affine::IDENTITY,
        })),
        rule: FillRule::NonZero,
    });
    list.items = vec![Item::Glyphs(word.clone())];
    let out = export_runs(&list, &[face]);
    let pages = read_glyphs(&out.pdf).expect("glyphs");
    assert_eq!(
        pages[0].shaded_clips.len(),
        1,
        "the outlines clip one shading"
    );
    let clip = &pages[0].shaded_clips[0];
    // The shading is painted through the run's outlines, which stand on
    // the baseline at 100 px from the run's origin rightwards.
    let advance: f64 = word.glyphs().iter().map(|g| g.advance).sum();
    assert!(clip.contains(150.0, 90.0), "{clip:?}");
    assert!(
        clip.left >= 100.0 && clip.right <= 100.0 + advance,
        "{clip:?}"
    );
    assert!((clip.bottom - 100.0).abs() < 2.0, "{clip:?}");
    let read: String = pages[0].glyphs.iter().map(|g| g.text.as_str()).collect();
    assert_eq!(read, "Shade");
}

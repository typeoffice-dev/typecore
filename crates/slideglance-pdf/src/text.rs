//! The text layer over a page's outlines: one invisible text object per
//! glyph run, each glyph's text standing on the glyph's outline.
//!
//! A glyph run is drawn as the outlines of its glyphs, the outlines every
//! backend draws. Nothing here replaces them: every run is shown in
//! rendering mode 3, which paints nothing, so what the layer adds is that
//! the page reads, searches and copies as text.
//!
//! Where a glyph stands is not computed a second time. The run states each
//! glyph's origin and turn, and the text object is written under the same
//! map its outline is drawn under: a glyph on the run's line is reached by
//! a `TJ` adjustment from the pen, a glyph lifted off it or turned starts a
//! text matrix of its own at its origin, turned with it.

use std::sync::Arc;

use pdf_writer::types::TextRenderingMode;
use pdf_writer::{Content, Name, Str, TextStr};
use slideglance_draw::{Affine, GlyphRun};
use slideglance_font::FontFace;

use crate::fonts::{Embedded, EmbeddedFace, FaceId, Fonts};
use crate::page::{Canvas, pdf_matrix};

/// How far two placements may differ before the pen is moved, in px. A
/// smaller step than this is below what the `f32` operands of a content
/// stream carry at slide coordinates.
const PLACEMENT_EPSILON: f64 = 1e-6;

/// One glyph and where its outline's origin sits, in the run's user space.
struct PlannedGlyph {
    glyph: u16,
    x: f64,
    y: f64,
    /// The glyph's turn about its origin, in degrees clockwise.
    rotate: f64,
}

/// The glyphs of one cluster: the glyphs one piece of the run's text was
/// shaped into.
struct PlannedCluster {
    /// The text the cluster draws, present when a reader must be told it
    /// rather than left to the `ToUnicode` map: a `.notdef`, or a glyph
    /// that draws other text elsewhere in the document.
    actual_text: Option<String>,
    glyphs: Vec<PlannedGlyph>,
}

/// One run ready to be written, once the document knows which faces it
/// could embed.
pub(crate) struct PlannedRun {
    /// The map the run's outlines were drawn under, its user space to the
    /// page's px.
    transform: Affine,
    face: FaceId,
    size: f64,
    clusters: Vec<PlannedCluster>,
}

/// The characters of `text` from character `start` to the start of the
/// next cluster, whichever way the run is ordered.
fn cluster_text(chars: &[char], starts: &[usize], start: usize) -> String {
    let end = starts
        .iter()
        .copied()
        .filter(|s| *s > start)
        .min()
        .unwrap_or(chars.len());
    chars
        .get(start..end)
        .map(|c| c.iter().collect())
        .unwrap_or_default()
}

/// Plan `run`, drawn from `face` under `at`: where each glyph's text goes
/// and what a reader has to be told about it, each glyph's text registered
/// with its face.
pub(crate) fn plan_run(
    run: &GlyphRun,
    face: &Arc<FontFace>,
    at: Affine,
    fonts: &mut Fonts,
) -> PlannedRun {
    let id = fonts.intern(face);
    let origin = run.origin();
    let chars: Vec<char> = run.text().chars().collect();
    let starts: Vec<usize> = run.glyphs().iter().map(|g| g.cluster).collect();
    let mut clusters: Vec<PlannedCluster> = Vec::new();
    let glyphs = run.glyphs();
    let mut index = 0;
    while index < glyphs.len() {
        let cluster = glyphs[index].cluster;
        let end = glyphs[index..]
            .iter()
            .position(|g| g.cluster != cluster)
            .map_or(glyphs.len(), |offset| index + offset);
        let source = cluster_text(&chars, &starts, cluster);
        let mut planned = Vec::with_capacity(end - index);
        let mut actual_text = false;
        for (position, glyph) in glyphs[index..end].iter().enumerate() {
            // The cluster's text belongs to the first of its glyphs; the
            // rest draw part of the same characters and carry no text of
            // their own, which keeps a decomposed character from being
            // extracted twice.
            let own = if position == 0 { source.as_str() } else { "" };
            actual_text |= fonts.use_glyph(id, glyph.id, own);
            planned.push(PlannedGlyph {
                glyph: glyph.id,
                x: origin.x + glyph.x,
                y: origin.y + glyph.y,
                rotate: glyph.rotate,
            });
        }
        clusters.push(PlannedCluster {
            actual_text: actual_text.then_some(source),
            glyphs: planned,
        });
        index = end;
    }
    PlannedRun {
        transform: at,
        face: id,
        size: run.size(),
        clusters,
    }
}

/// One item of a `TJ` array: a glyph to show or a step of the pen.
enum TjItem {
    Glyph(u16),
    Adjust(f32),
}

/// Write every planned run of one page into the canvas, and count the
/// runs whose face could not be embedded.
pub(crate) fn write_runs(
    canvas: &mut Canvas,
    runs: &[PlannedRun],
    embedded: &Embedded,
    undrawn: &mut usize,
) {
    for run in runs {
        let Some(face) = embedded.get(run.face) else {
            *undrawn += 1;
            continue;
        };
        let name = canvas.font(face.font);
        write_run(&mut canvas.content, run, face, &name);
    }
}

/// The text matrix that stands a glyph at `x`, `y` turned by `rotate`
/// degrees clockwise: text space is y-up, the run's space y-down.
fn text_matrix(x: f64, y: f64, rotate: f64) -> [f32; 6] {
    let (sin, cos) = libm::sincos(rotate.to_radians());
    [
        cos as f32,
        sin as f32,
        sin as f32,
        -cos as f32,
        x as f32,
        y as f32,
    ]
}

/// One run as a text object under the map its outlines carry.
fn write_run(content: &mut Content, run: &PlannedRun, face: &EmbeddedFace, font: &str) {
    let size = run.size;
    content.save_state();
    content.transform(pdf_matrix(run.transform));
    content.begin_text();
    content.set_text_rendering_mode(TextRenderingMode::Invisible);
    content.set_font(Name(font.as_bytes()), size as f32);

    // The line's origin in the run's space and how far along it the pen
    // has walked; `None` before the first glyph and after a turned one.
    let mut line: Option<(f64, f64)> = None;
    let mut pen = 0.0_f64;
    let mut items: Vec<TjItem> = Vec::new();
    for cluster in &run.clusters {
        if let Some(text) = &cluster.actual_text {
            flush(content, &mut items);
            content
                .begin_marked_content_with_properties(Name(b"Span"))
                .properties()
                .actual_text(TextStr(text));
        }
        for glyph in &cluster.glyphs {
            let Some(cid) = face.cid(glyph.glyph) else {
                continue;
            };
            let turned = glyph.rotate.abs() > PLACEMENT_EPSILON;
            match line {
                Some((lx, ly)) if !turned && (glyph.y - ly).abs() <= PLACEMENT_EPSILON => {
                    let delta = glyph.x - (lx + pen);
                    let adjust = (-delta / size * 1000.0) as f32;
                    if adjust != 0.0 {
                        items.push(TjItem::Adjust(adjust));
                        // The pen moves by what the file states, not by
                        // what was asked for, so the next step corrects
                        // the difference instead of carrying it.
                        pen -= f64::from(adjust) / 1000.0 * size;
                    }
                }
                _ => {
                    // A first glyph, a glyph lifted or dropped off the
                    // line, or a turned one starts a matrix of its own.
                    flush(content, &mut items);
                    content.set_text_matrix(text_matrix(glyph.x, glyph.y, glyph.rotate));
                    line = (!turned).then_some((glyph.x, glyph.y));
                    pen = 0.0;
                }
            }
            items.push(TjItem::Glyph(cid));
            pen += face.advance_px(glyph.glyph, size);
            if turned {
                flush(content, &mut items);
            }
        }
        if cluster.actual_text.is_some() {
            flush(content, &mut items);
            content.end_marked_content();
        }
    }
    flush(content, &mut items);
    content.end_text();
    content.restore_state();
}

/// Write the pending glyphs and steps as one `TJ`.
fn flush(content: &mut Content, items: &mut Vec<TjItem>) {
    if items.is_empty() {
        return;
    }
    let mut show = content.show_positioned();
    let mut array = show.items();
    let mut codes: Vec<u8> = Vec::new();
    for item in items.iter() {
        match item {
            TjItem::Glyph(cid) => codes.extend_from_slice(&cid.to_be_bytes()),
            TjItem::Adjust(amount) => {
                if !codes.is_empty() {
                    array.show(Str(&codes));
                    codes.clear();
                }
                array.adjust(*amount);
            }
        }
    }
    if !codes.is_empty() {
        array.show(Str(&codes));
    }
    drop(array);
    drop(show);
    items.clear();
}

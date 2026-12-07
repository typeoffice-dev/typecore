//! A picture that cannot be shown, as PowerPoint 16.114 writes it into its PDF (measured): a
//! white box over the picture's place with a black border of one point inside it, the icon
//! 14 points wide 7 points in from the box's top left corner, and the words in 10.5 point
//! type from 27.5 points in, 12.5 points a line, wrapped at the box's right edge less
//! 4 points and cut to the box. Every length is in points on the page, whatever the scale
//! the picture is placed at. The icon and the words are the caller's ([`UnshownMark`]); the
//! words go into the page's text layer.

use std::fmt;
use std::sync::Arc;

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    Affine, DisplayList, FaceRef, Fill, FillRule, Glyph, GlyphRun, Item, Paint, Point, Rect,
};
use typecore_font::{FontFace, ShapeOptions, shape};
use typecore_image::{SvgFonts, read_svg};

use crate::draw::{Walk, render_items, render_run_in};
use crate::error::PageError;
use crate::page::{Canvas, PT_PER_PX};
use crate::paths::emit_rect;

/// The border's width, the icon's side and how far in it and the words stand.
const BORDER_PT: f64 = 1.0;
const ICON_PT: f64 = 14.0;
const INSET_PT: f64 = 7.0;
/// Where the words start from the box's left edge and what they keep clear of its right.
const WORDS_LEFT_PT: f64 = 27.5;
const WORDS_RIGHT_PT: f64 = 4.0;
/// The words' size and line spacing.
const WORDS_PT: f64 = 10.5;
const LINE_PT: f64 = 12.5;

/// What the caller marks a picture that cannot be shown with in a PDF: its words for it
/// (「그림을 표시할 수 없습니다.」), the face they are set in, and the icon, a drawing whose
/// paths are filled in `ink` over a square the list's width wide.
#[derive(Clone)]
pub struct UnshownMark {
    pub words: String,
    pub face: Arc<FontFace>,
    pub icon: Option<Arc<DisplayList>>,
    pub ink: Rgb,
}

impl UnshownMark {
    /// An icon for the mark from the SVG document `svg`, a square `side` px wide (a design of
    /// the app's icon set); `None` when it does not read.
    #[must_use]
    pub fn icon_from_svg(svg: &str, side: f64) -> Option<Arc<DisplayList>> {
        read_svg(svg.as_bytes(), side, side, &SvgFonts::new(&[]))
            .ok()
            .map(|picture| Arc::new(picture.list))
    }
}

impl PartialEq for UnshownMark {
    fn eq(&self, other: &Self) -> bool {
        self.words == other.words
            && Arc::ptr_eq(&self.face, &other.face)
            && match (&self.icon, &other.icon) {
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            }
            && self.ink == other.ink
    }
}

impl Eq for UnshownMark {}

impl fmt::Debug for UnshownMark {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UnshownMark")
            .field("words", &self.words)
            .field("face", &self.face.family_name())
            .field("icon", &self.icon.is_some())
            .field("ink", &self.ink)
            .finish()
    }
}

/// A length in points on the page as the walk's px.
fn px(points: f64) -> f64 {
    points / PT_PER_PX
}

/// The picture at `dest` under `at` as a box that cannot be shown, marked with `mark` when
/// the caller gave one.
pub(crate) fn unshown_box(
    dest: Rect,
    at: Affine,
    mark: Option<&UnshownMark>,
    canvas: &mut Canvas,
    walk: &mut Walk<'_, '_>,
) -> Result<(), PageError> {
    let area = at.covering(dest);
    let content = &mut canvas.content;
    content.save_state();
    emit_rect(area, None, content);
    content.set_fill_rgb(1.0, 1.0, 1.0);
    content.fill_nonzero();
    let width = px(BORDER_PT);
    if area.width > width && area.height > width {
        let half = width / 2.0;
        let inner = Rect::new(
            area.x + half,
            area.y + half,
            area.width - width,
            area.height - width,
        );
        emit_rect(inner, None, content);
        content.set_stroke_rgb(0.0, 0.0, 0.0);
        content.set_line_width(width as f32);
        content.stroke();
    }
    // What follows is cut to the box.
    emit_rect(area, None, content);
    content.clip_nonzero().end_path();
    if let Some(mark) = mark {
        if let Some(icon) = &mark.icon {
            let side = icon.bounds().width.max(f64::MIN_POSITIVE);
            let place = Affine::translate(area.x + px(INSET_PT), area.y + px(INSET_PT))
                .then(Affine::scale(px(ICON_PT) / side, px(ICON_PT) / side));
            let items = inked(&icon.items, mark.ink);
            render_items(&items, icon, place, canvas, walk)?;
        }
        words(area, mark, canvas, walk)?;
    }
    canvas.content.restore_state();
    Ok(())
}

/// `items` with every path filled in `ink`: an icon drawn in the mark's colour.
fn inked(items: &[Item], ink: Rgb) -> Vec<Item> {
    items
        .iter()
        .map(|item| match item {
            Item::Path(p) => {
                let mut p = p.clone();
                if p.fill.is_some() {
                    p.fill = Some(Fill {
                        paint: Paint::Solid(ResolvedColor::new(ink, 1.0)),
                        rule: p.fill.as_ref().map_or(FillRule::NonZero, |f| f.rule),
                    });
                }
                Item::Path(p)
            }
            Item::Group(g) => {
                let mut g = g.clone();
                g.items = inked(&g.items, ink);
                Item::Group(g)
            }
            other => other.clone(),
        })
        .collect()
}

/// The mark's words over `area`, broken into lines at the width they are given, one run a
/// line in the page's text layer.
fn words(
    area: Rect,
    mark: &UnshownMark,
    canvas: &mut Canvas,
    walk: &mut Walk<'_, '_>,
) -> Result<(), PageError> {
    let face = &mark.face;
    let size = px(WORDS_PT);
    let em = f64::from(face.units_per_em().max(1));
    let scale = size / em;
    let width = (area.width - px(WORDS_LEFT_PT) - px(WORDS_RIGHT_PT)).max(size);
    let ascent = f64::from(face.ascender()) * scale;
    let shaped = shape(face, &mark.words, ShapeOptions::default());
    // The byte where each character starts, so a glyph's cluster reads as a character index.
    let starts: Vec<usize> = mark.words.char_indices().map(|(i, _)| i).collect();
    let char_of = |byte: u32| starts.partition_point(|s| *s < byte as usize);
    let mut lines: Vec<Vec<(u16, usize, f64, f64)>> = vec![Vec::new()];
    let mut x = 0.0;
    for g in &shaped {
        let advance = f64::from(g.x_advance) * scale;
        let line = lines.last().map_or(0, Vec::len);
        // A glyph that would pass the width starts the next line; a line holds one at least.
        if line > 0 && x + advance > width {
            lines.push(Vec::new());
            x = 0.0;
        }
        if let Some(line) = lines.last_mut() {
            line.push((
                g.glyph.0,
                char_of(g.cluster),
                x + f64::from(g.x_offset) * scale,
                advance,
            ));
        }
        x += advance;
    }
    // A box of no size holds no words.
    let Ok(mut scope) = DisplayList::new(area.width.max(1.0), area.height.max(1.0)) else {
        return Ok(());
    };
    let family = face.family_name().unwrap_or_default();
    let Some(id) = scope.add_face(FaceRef {
        family,
        weight: 400,
        italic: false,
    }) else {
        return Ok(());
    };
    let chars: Vec<char> = mark.words.chars().collect();
    for (n, line) in lines.iter().enumerate() {
        let (Some(first), Some(last)) = (line.first(), line.last()) else {
            continue;
        };
        let (from, to) = (first.1, (last.1 + 1).min(chars.len()));
        let text: String = chars[from..to.max(from)].iter().collect();
        let start = first.2;
        let glyphs: Vec<Glyph> = line
            .iter()
            .map(|&(id, cluster, gx, advance)| Glyph {
                id,
                cluster: cluster - from,
                x: gx - start,
                y: 0.0,
                advance,
                rotate: 0.0,
            })
            .collect();
        let origin = Point::new(
            area.x + px(WORDS_LEFT_PT),
            area.y + px(INSET_PT) + ascent + n as f64 * px(LINE_PT),
        );
        // Every number is finite and every cluster within the line's text, which the run checks.
        let Ok(mut run) = GlyphRun::new(id, size, origin, text, glyphs) else {
            continue;
        };
        run.fill = Some(Fill {
            paint: Paint::Solid(ResolvedColor::new(Rgb::new(0, 0, 0), 1.0)),
            rule: FillRule::NonZero,
        });
        run.text_layer = true;
        render_run_in(&run, face, &scope, Affine::IDENTITY, canvas, walk)?;
    }
    Ok(())
}

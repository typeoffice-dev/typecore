//! A face drawn past its shape's outline: for a solid whose planes cut it there, where a smooth
//! edge of its own would thin the plane's, and for the fill of a solid, which reaches past the
//! outline under its line.

use typecore_color::ResolvedColor;
use typecore_draw::{Affine, DisplayList, DrawError, Group, Item, Opacity, Paint, Path, PathItem};

use super::face::{Align, Face, fill_of, is_clipped_picture, strokes_of};
use crate::error::RenderError;
use crate::fill::{Notes, Placement};
use crate::geometry::Drawn;
use crate::three_d::has_ends;

impl Face<'_> {
    /// The fill of the face, which covers `area` in place of what the first path `drawn` fills
    /// bounds, laid out over a box `by` px larger on every side than the shape's.
    pub(crate) fn fill_past(
        &self,
        drawn: &Drawn,
        (area, by): (Option<&Path>, f64),
        list: &mut DisplayList,
        notes: &mut Notes,
    ) -> Result<Vec<Item>, RenderError> {
        let (w, h) = self.placement.size.unwrap_or((0.0, 0.0));
        // The larger box stands `by` px up and to the left of the shape's.
        let (into, back) = (Affine::translate(by, by), Affine::translate(-by, -by));
        let larger = if w > 0.0 && h > 0.0 {
            Affine::scale((w + 2.0 * by) / w, (h + 2.0 * by) / h)
        } else {
            into
        };
        let face = Face {
            outline: None,
            placement: Placement {
                size: Some((w + 2.0 * by, h + 2.0 * by)),
                to_page: self.placement.to_page.map(|to_page| to_page.then(back)),
                ..self.placement
            },
            clip: area.unwrap_or(&self.clip).transformed(into),
            ..self.clone()
        };
        let items = if self.background.is_none()
            && let Some(pic) = is_clipped_picture(self.fill)
        {
            vec![face.clipped_picture(pic, list, notes)?]
        } else {
            let filled: Vec<(&Path, Option<ResolvedColor>)> = match drawn {
                Drawn::Single(path) => vec![(path, None)],
                Drawn::Layers { fills, .. } => fills.iter().map(|(p, over)| (p, *over)).collect(),
            };
            let mut items = Vec::new();
            for (index, (path, overlay)) in filled.into_iter().enumerate() {
                let covered = area.filter(|_| index == 0).unwrap_or(path);
                let paints = face
                    .paint(&path.transformed(larger), list, notes)?
                    .into_iter()
                    .chain(overlay.map(Paint::Solid));
                items.extend(paints.map(|paint| {
                    Item::Path(PathItem::filled(covered.transformed(into), fill_of(paint)))
                }));
            }
            items
        };
        if items.is_empty() {
            return Ok(items);
        }
        let mut group = Group::new(items);
        group.transform = back;
        Ok(vec![Item::Group(group)])
    }

    /// The line of the face, which covers `edge` in place of what a stroke along the shape's
    /// outline does, and along every path `drawn` strokes besides.
    pub(crate) fn line_past(&self, drawn: &Drawn, edge: &Path) -> Result<Vec<Item>, DrawError> {
        let drawn_scale = if self.align == Align::Inside {
            2.0
        } else {
            1.0
        };
        let mut lines = Vec::new();
        let mut along = None;
        for path in strokes_of(drawn) {
            let Some(mut stroke) = self.stroke(path, drawn_scale)? else {
                continue;
            };
            let clear = whole(&mut stroke.paint);
            along.get_or_insert_with(|| (stroke.paint.clone(), clear));
            if matches!(drawn, Drawn::Layers { .. }) {
                lines.push(Item::Path(PathItem::stroked(path.clone(), stroke)));
            }
        }
        let Some((paint, alpha)) = along else {
            return Ok(Vec::new());
        };
        let one_colour = matches!(paint, Paint::Solid(_));
        lines.push(Item::Path(PathItem::filled(edge.clone(), fill_of(paint))));
        if !one_colour {
            // Its heads are painted for themselves.
            let ended = strokes_of(drawn).into_iter().filter(|path| has_ends(path));
            let ended: Vec<&Path> = ended.collect();
            lines.extend(self.heads(&ended)?.into_iter().flatten());
        }
        if alpha >= 1.0 {
            return Ok(lines);
        }
        // The line covers a place once, however many of its parts lie there.
        let mut group = Group::new(lines);
        group.opacity = Opacity::new(alpha)?;
        Ok(vec![Item::Group(group)])
    }
}

/// `paint` made whole where it is one colour, and how much of it showed.
fn whole(paint: &mut Paint) -> f64 {
    match paint {
        Paint::Solid(colour) => {
            let alpha = colour.alpha;
            *colour = ResolvedColor::opaque(colour.rgb);
            alpha
        }
        _ => 1.0,
    }
}

//! A `WordArt` body's bent glyphs painted: each glyph's outline filled with
//! its run's colour, or with its run's gradient, pattern or picture laid over
//! the box of every warped glyph (SlideGlance 1's `emit` of `text/warp_path.rs`). A warped
//! glyph takes no outline, bold stroke, highlight, line or effect, as
//! SlideGlance 1's path mode drew none.

use typecore_draw::{DisplayList, Fill, FillRule, Group, Item, Paint, PathItem};
use typecore_text::applied::ParagraphPaint;
use typecore_text::drawn::DrawnWarp;

use super::fill::RunFills;
use super::links::RunLinks;
use super::paint::text_color;
use crate::error::RenderError;
use crate::fill::Notes;

/// The items of `warped`, each glyph painted as `paints` state its run; a run
/// stating no fill draws nothing. The glyphs of a linked run stand in one group that carries its
/// links, found through `links`.
pub(crate) fn warp_items(
    warped: &DrawnWarp,
    paints: &[ParagraphPaint<'_>],
    (fills, links, list): (&RunFills<'_>, Option<&RunLinks<'_>>, &mut DisplayList),
    notes: &mut Notes,
) -> Result<Vec<Item>, RenderError> {
    let mut items = Vec::with_capacity(warped.glyphs.len());
    let mut linked: Option<((usize, usize), Group)> = None;
    for glyph in &warped.glyphs {
        let run = (glyph.paragraph, glyph.run);
        let paint = paints
            .get(glyph.paragraph)
            .and_then(|p| p.runs.get(glyph.run))
            .cloned()
            .unwrap_or_default();
        if linked.as_ref().is_none_or(|(of, _)| *of != run) {
            items.extend(linked.take().map(|(_, group)| Item::Group(group)));
            let (link, hover) = links.map(|l| l.of(&paint)).unwrap_or_default();
            if link.is_some() || hover.is_some() {
                let mut group = Group::new(Vec::new());
                (group.link, group.hover) = (link, hover);
                linked = Some((run, group));
            }
        }
        let over = match (&paint.fill, warped.ink) {
            (Some(fill), Some(ink)) => fills.over(fill, ink, list, notes)?,
            _ => None,
        };
        let Some(paint) = over.or_else(|| text_color(&paint).map(Paint::Solid)) else {
            continue;
        };
        let drawn = Item::Path(PathItem::filled(
            glyph.outline.clone(),
            Fill {
                paint,
                rule: FillRule::NonZero,
            },
        ));
        match &mut linked {
            Some((_, group)) => group.items.push(drawn),
            None => items.push(drawn),
        }
    }
    items.extend(linked.map(|(_, group)| Item::Group(group)));
    Ok(items)
}

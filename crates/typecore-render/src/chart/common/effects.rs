//! The effects of a chart's series: what one draws under a shape or a line, what it draws on the shape
//! itself, and the copies a scaled or skewed shadow draws.

use typecore_draw::{Affine, Clip, EdgeMode, FillRule, Group, Item};
use typecore_model::chart::ChartSeries;

use crate::chart::context::{Chart, Env};
use crate::chart::paint::rect_path;
use crate::chart::scale::Rect;
use crate::effects::spec::{EffectList, EffectsSpec};
use crate::effects::{self, items_bbox};
use crate::error::RenderError;
use crate::transform::Frame;

/// The outer shadow of `effects`, which lies under the shapes of every series, with the glow, the soft edge
/// and the blur of the shape it is cast from ([`Env::shadowed`]). An effect graph is drawn whole as one.
///
/// PowerPoint 16.114 for Mac cast it so from the shapes and the markers of a chart too
/// (`testing/powerpoint-probes/chart-styles`, `joined`).
pub(crate) fn shadow_effects(effects: &EffectsSpec) -> Option<EffectsSpec> {
    let EffectsSpec::List(list) = effects else {
        return Some(effects.clone());
    };
    list.outer_shadow.as_ref()?;
    listed(EffectList {
        outer_shadow: list.outer_shadow.clone(),
        glow: list.glow,
        soft_edge: list.soft_edge,
        blur: list.blur,
        ..EffectList::default()
    })
}

/// The glow of `effects`, which lies right under its shape.
pub(crate) fn glow_effects(effects: &EffectsSpec) -> Option<EffectsSpec> {
    let EffectsSpec::List(list) = effects else {
        return None;
    };
    listed(EffectList {
        glow: list.glow,
        ..EffectList::default()
    })
}

/// `list` where it holds an effect.
fn listed(list: EffectList) -> Option<EffectsSpec> {
    (!list.is_empty()).then(|| EffectsSpec::List(Box::new(list)))
}

/// The effects of a series' own list that PowerPoint draws round its line and under it: the outer
/// shadow, the preset shadow and the glow. An effect graph is drawn whole under the line.
fn under_effects(effects: &EffectsSpec) -> Option<EffectsSpec> {
    let EffectsSpec::List(list) = effects else {
        return Some(effects.clone());
    };
    listed(EffectList {
        outer_shadow: list.outer_shadow.clone(),
        preset_shadow: list.preset_shadow.clone(),
        glow: list.glow,
        ..EffectList::default()
    })
}

/// What `effects` draw with a shape itself: its inner shadow, its soft edge, its blur and its fill
/// overlay, and the preset shadow and the reflection too, which lie over the shapes drawn before it and
/// which its key shows as well. An inner shadow and an overlay lie on a fill alone, and the preset shadow
/// of a shape without one is its caller's to draw ([`preset_effects`]).
///
/// PowerPoint 16.114 for Mac (`testing/powerpoint-probes/chart-styles`, `lit` and `unfilled`): columns and
/// slices with each of them, and columns with a border and no fill.
pub(crate) fn body_effects(effects: &EffectsSpec, filled: bool) -> Option<EffectsSpec> {
    let EffectsSpec::List(list) = effects else {
        return None;
    };
    listed(EffectList {
        outer_shadow: None,
        glow: None,
        inner_shadow: list.inner_shadow.clone().filter(|_| filled),
        fill_overlay: list.fill_overlay.clone().filter(|_| filled),
        preset_shadow: list.preset_shadow.clone().filter(|_| filled),
        ..EffectList::clone(list)
    })
}

/// The preset shadow of `effects`.
pub(crate) fn preset_effects(effects: &EffectsSpec) -> Option<EffectsSpec> {
    let EffectsSpec::List(list) = effects else {
        return None;
    };
    listed(EffectList {
        preset_shadow: list.preset_shadow.clone(),
        ..EffectList::default()
    })
}

/// Whether a shadow of `effects` scales or skews its silhouette.
fn transformed(effects: &EffectsSpec) -> bool {
    match effects {
        EffectsSpec::List(list) => list
            .outer_shadow
            .as_ref()
            .is_some_and(|sh| sh.scale != (1.0, 1.0) || sh.skew.0 != 0.0 || sh.skew.1 != 0.0),
        EffectsSpec::Dag(_) => false,
    }
}

/// `items` moved so that `rect`'s corner is their origin.
pub(crate) fn moved(items: Vec<Item>, x: f64, y: f64) -> Item {
    let mut group = Group::new(items);
    group.transform = Affine::translate(x, y);
    Item::Group(group)
}

impl Env<'_> {
    /// `body`, drawn in its own `w` by `h` box, with the effects of `spec`: the copies behind it, then
    /// the body under the filter.
    pub(crate) fn effected(
        &self,
        spec: &EffectsSpec,
        body: Vec<Item>,
        w: f64,
        h: f64,
    ) -> Result<Vec<Item>, RenderError> {
        let frame = Frame {
            w,
            h,
            ..Frame::default()
        };
        let mut sink = self.sink.borrow_mut();
        let sink = &mut *sink;
        effects::apply(spec, body, &frame, None, sink.list, &mut sink.notes)
    }

    /// What `spec` draws under `body`, drawn in its own `w` by `h` box, for a caller that draws the
    /// body itself.
    pub(crate) fn under(
        &self,
        spec: &EffectsSpec,
        body: &[Item],
        w: f64,
        h: f64,
    ) -> Result<Vec<Item>, RenderError> {
        let frame = Frame {
            w,
            h,
            ..Frame::default()
        };
        let mut sink = self.sink.borrow_mut();
        let sink = &mut *sink;
        effects::under(spec, body, &frame, None, sink.list, &mut sink.notes)
    }

    /// The shadows `spec` casts under `body`, drawn in its own `w` by `h` box, for a caller that draws the
    /// body and its glow itself. A graph of effects is drawn whole.
    pub(crate) fn shadowed(
        &self,
        spec: &EffectsSpec,
        body: &[Item],
        w: f64,
        h: f64,
    ) -> Result<Vec<Item>, RenderError> {
        if matches!(spec, EffectsSpec::Dag(_)) {
            return self.under(spec, body, w, h);
        }
        let frame = Frame {
            w,
            h,
            ..Frame::default()
        };
        let mut sink = self.sink.borrow_mut();
        let sink = &mut *sink;
        effects::shadows(spec, body, &frame, None, sink.list, &mut sink.notes)
    }
}

impl Chart<'_, '_> {
    /// The series' own outer shadow and glow ([`under_effects`]) of `content`, its line or
    /// slices, for the caller to put under the series; nothing where the series states
    /// neither. A shadow that scales or skews is left to [`Chart::series_shadow_copies`]. The
    /// content is not in it, so that the antialiased edge of a mark is drawn once.
    pub(crate) fn series_under_layer(
        &self,
        series: &ChartSeries<'_>,
        content: &[Item],
    ) -> Result<Vec<Item>, RenderError> {
        let Some(own) = self.env.effects(series.look.effects)? else {
            return Ok(Vec::new());
        };
        let Some(mut under) = under_effects(&own) else {
            return Ok(Vec::new());
        };
        if transformed(&under)
            && let EffectsSpec::List(list) = &mut under
        {
            list.outer_shadow = None;
            if list.is_empty() {
                return Ok(Vec::new());
            }
        }
        let Some(bounds) = items_bbox(content) else {
            return Ok(Vec::new());
        };
        let (w, h) = (bounds.x + bounds.width, bounds.y + bounds.height);
        self.env.under(&under, content, w, h)
    }

    /// The copies a series' own scaled or skewed outer shadow draws, one for each of
    /// `pieces` (a mark and its box), for the caller to put under the series; nothing where
    /// the series' shadow neither scales nor skews.
    ///
    /// Measured in PowerPoint 16.113.2's PDF export: a line series' shadow of `@sx @sy` 80%
    /// at `ctr` was one picture of the whole line centred on the box of its points, 572.88
    /// pt wide for a line 701.66 pt wide stroked 4 pt (80% of both, and the blur); a pie's
    /// shadow of 80% at `ctr` was one picture per slice centred on that slice's own box,
    /// and one flipped at `b` with `@kx` 20 degrees leaned each slice's copy from the
    /// bottom of its own box.
    pub(crate) fn series_shadow_copies(
        &self,
        series: &ChartSeries<'_>,
        pieces: &[ShadowPiece],
    ) -> Result<Vec<Item>, RenderError> {
        let Some(EffectsSpec::List(list)) = self.env.effects(series.look.effects)? else {
            return Ok(Vec::new());
        };
        let Some(shadow) = list.outer_shadow.clone() else {
            return Ok(Vec::new());
        };
        let only = EffectsSpec::List(Box::new(EffectList {
            outer_shadow: Some(shadow),
            ..EffectList::default()
        }));
        if !transformed(&only) {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        for piece in pieces {
            let r = piece.rect;
            let body = vec![moved(piece.body.clone(), -r.x, -r.y)];
            let copies = self.env.under(&only, &body, r.w, r.h)?;
            if !copies.is_empty() {
                out.push(moved(copies, r.x, r.y));
            }
        }
        Ok(out)
    }
}

/// A mark of a series and the box a transformed shadow's copy of it is anchored on. The two
/// travel together because a copy anchored on another mark's box is drawn in the wrong
/// place with nothing to show it.
pub(crate) struct ShadowPiece {
    /// The mark as drawn, in the drawing's frame.
    pub body: Vec<Item>,
    /// Its box, in the same frame.
    pub rect: Rect,
}

/// `items` clipped to `rect`; nothing for no items.
pub(crate) fn clipped_to(items: Vec<Item>, rect: Rect) -> Result<Vec<Item>, RenderError> {
    if items.is_empty() {
        return Ok(Vec::new());
    }
    let mut group = Group::new(items);
    group.clip = Some(Clip {
        path: rect_path(rect)?,
        rule: FillRule::NonZero,
        edges: EdgeMode::Smooth,
    });
    Ok(vec![Item::Group(group)])
}

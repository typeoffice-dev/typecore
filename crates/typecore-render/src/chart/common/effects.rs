//! The effects of a chart's series: what one draws under a shape or a line, what it draws on the shape
//! itself, and the copies a scaled or skewed shadow draws.

use typecore_draw::{Affine, Clip, EdgeMode, FillRule, Group, Item};
use typecore_model::chart::ChartSeries;

use crate::chart::context::{Chart, Env};
use crate::chart::paint::rect_path;
use crate::chart::scale::Rect;
use crate::effects;
use crate::effects::spec::{EffectList, EffectsSpec};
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

/// `effects` without its preset shadow.
pub(crate) fn without_preset(effects: EffectsSpec) -> Option<EffectsSpec> {
    let EffectsSpec::List(list) = effects else {
        return Some(effects);
    };
    listed(EffectList {
        preset_shadow: None,
        ..*list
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

/// What the effects a series states draw under its line, apart from one another.
#[derive(Default)]
pub(crate) struct UnderLine {
    /// Its shadow, for the caller to draw under the lines and the markers of every series.
    pub shadow: Vec<Item>,
    /// Its glow and its preset shadow, for the caller to draw right under the line.
    pub glow: Vec<Item>,
}

impl Chart<'_, '_> {
    /// What the effects of `series` draw under its `line`, which runs `through` a box, its stroke left out.
    ///
    /// PowerPoint 16.114 for Mac drew the shadows of all series, each that of its line and of its markers,
    /// before the first line (`testing/powerpoint-probes/chart-styles`, `lit`). A shadow that scales or
    /// skews is a copy of the whole line anchored on its box, its stroke included: 16.113.2 drew one of
    /// `@sx @sy` 80% at `ctr` as one picture of the whole line centred on the box of its points, 572.88 pt
    /// wide for a line 701.66 pt wide stroked 4 pt (80% of both, and the blur), and a flattened copy of a
    /// smoothed line 3.5 px lower than one anchored on the points alone.
    pub(crate) fn under_line(
        &self,
        series: &ChartSeries<'_>,
        line: &[Item],
        through: (f64, f64, f64, f64),
    ) -> Result<UnderLine, RenderError> {
        let own = self.env.effects(series.look.effects)?;
        let Some(own) = own.filter(|_| !line.is_empty()) else {
            return Ok(UnderLine::default());
        };
        let px = self.series_line_px(series);
        let (x, y) = (through.0 - px / 2.0, through.1 - px / 2.0);
        let (w, h) = (through.2 + px, through.3 + px);
        let body = [moved(line.to_vec(), -x, -y)];
        let placed = |drawn: Vec<Item>| match drawn.is_empty() {
            true => drawn,
            false => vec![moved(drawn, x, y)],
        };
        let shadow = match shadow_effects(&own) {
            Some(shadow) => self.env.shadowed(&shadow, &body, w, h)?,
            None => Vec::new(),
        };
        let mut glow = Vec::new();
        for effects in [preset_effects(&own), glow_effects(&own)]
            .into_iter()
            .flatten()
        {
            glow.extend(self.env.under(&effects, &body, w, h)?);
        }
        Ok(UnderLine {
            shadow: placed(shadow),
            glow: placed(glow),
        })
    }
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

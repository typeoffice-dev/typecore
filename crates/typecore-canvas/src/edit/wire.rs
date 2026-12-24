//! The path a connector would take while it is drawn or one of its ends is dragged: where its
//! ends go, the connection sites near them, and the route between them, the one the build draws
//! once the drag ends. PowerPoint 16.114 shows the same (measured): the elbow or the curve
//! routed between the two places at every move of the pointer.
//!
//! **One frame.** It reads the element under the pointer and routes one connector, however large
//! the document.

use std::collections::BTreeMap;

use typecore_draw::{NodeKey, Point, Rect};
use typecore_model::geometry::{
    ConnectionSite, ConnectorArea, GluedEnd, connector_route, routed_family,
};
use typecore_render::boxes::edit::{ElementFrame, ElementGeometry, PlacedSite, preset_outline};

use super::{Attach, SITE_REACH};
use crate::hit::Answers;

/// EMU in a page px.
const EMU_PER_PX: f64 = 9525.0;
/// The parts of a degree the geometry's angles are written in.
const PER_DEGREE: f64 = 60_000.0;

/// The connection site an end is glued to.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct GluedTo {
    key: NodeKey,
    site: PlacedSite,
    /// The shape's box before its own turn, page px.
    area: Rect,
}

/// A place an end of a connector goes to.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct EndPlace {
    pub(super) at: Point,
    pub(super) glued: Option<GluedTo>,
    /// Every connection site of the element under it.
    pub(super) sites: Vec<Point>,
}

impl EndPlace {
    /// A place glued to nothing.
    pub(super) fn free(at: Point) -> Self {
        EndPlace {
            at,
            glued: None,
            sites: Vec::new(),
        }
    }

    /// What an intent says of it.
    pub(super) fn attach(self) -> Attach {
        match self.glued {
            Some(to) => Attach::Site {
                key: to.key,
                index: to.site.index,
            },
            None => Attach::Point {
                x: self.at.x,
                y: self.at.y,
            },
        }
    }

    /// The end as a route reads it, the connector's other end at `other`.
    fn routed(&self, other: Point) -> GluedEnd {
        let emu = |p: Point| (p.x * EMU_PER_PX, p.y * EMU_PER_PX);
        let (x, y) = emu(self.at);
        match &self.glued {
            Some(GluedTo { site, area, .. }) => GluedEnd {
                site: ConnectionSite {
                    x,
                    y,
                    angle: site.angle * PER_DEGREE,
                },
                area: ConnectorArea {
                    left: area.x * EMU_PER_PX,
                    top: area.y * EMU_PER_PX,
                    right: area.right() * EMU_PER_PX,
                    bottom: area.bottom() * EMU_PER_PX,
                },
            },
            None => GluedEnd::free((x, y), emu(other)),
        }
    }
}

/// The box of `e` on the page before its own turn, about its centre.
fn upright(e: &ElementGeometry) -> Rect {
    let [a, b, c, _] = e.corners();
    let centre = e.centre();
    let (w, h) = (
        libm::hypot(b.x - a.x, b.y - a.y),
        libm::hypot(c.x - b.x, c.y - b.y),
    );
    Rect::new(centre.x - w / 2.0, centre.y - h / 2.0, w, h)
}

/// Where the end `end` (0 the start) of the connector `e` that is left alone stands, `at`, glued
/// as it is.
pub(super) fn standing(
    slide: &dyn Answers,
    e: &ElementGeometry,
    end: usize,
    at: Point,
) -> EndPlace {
    let glued = e.glue[end].and_then(|glue| {
        let shape = slide.elements().iter().find(|s| s.id == Some(glue.shape))?;
        let site = shape.connection_sites().into_iter().nth(glue.site)?;
        Some(GluedTo {
            key: NodeKey::new(shape.key.as_str()).ok()?,
            site,
            area: upright(shape),
        })
    });
    EndPlace {
        at,
        glued,
        sites: Vec::new(),
    }
}

/// The path a connector of the preset `preset` takes from `from` to `to`: the segment between
/// them, and the route of an elbow or a curve.
pub(super) fn path(preset: &str, from: &EndPlace, to: &EndPlace) -> Vec<Point> {
    let Some((family, _)) = routed_family(preset) else {
        return vec![from.at, to.at];
    };
    let route = connector_route(&from.routed(to.at), &to.routed(from.at));
    let frame = ElementFrame {
        x: route.frame.x / EMU_PER_PX,
        y: route.frame.y / EMU_PER_PX,
        width: route.frame.width / EMU_PER_PX,
        height: route.frame.height / EMU_PER_PX,
        rotation: route.frame.rotation / PER_DEGREE,
        flip_h: route.frame.flip_h,
        flip_v: route.frame.flip_v,
    };
    let adjust: BTreeMap<String, f64> = route
        .adjust
        .iter()
        .enumerate()
        .map(|(i, v)| (format!("adj{}", i + 1), *v as f64))
        .collect();
    preset_outline(&format!("{family}{}", route.runs), &adjust, &frame)
        .into_iter()
        .flat_map(|part| part.points)
        .collect()
}

/// Where an end dragged to the page point `at` stands: on the nearest connection site within
/// [`SITE_REACH`] of the element under the point, or at the point. `but` is the connector itself,
/// which takes no end; none for one being drawn.
pub(super) fn attach(
    slide: &dyn Answers,
    but: Option<&NodeKey>,
    at: (f64, f64),
    scale: f64,
) -> EndPlace {
    let p = Point::new(at.0, at.1);
    let Some((owner, sites)) = slide.sites_at(at.0, at.1, scale, but) else {
        return EndPlace::free(p);
    };
    let reach = if scale > 0.0 { SITE_REACH / scale } else { 0.0 };
    let points = sites.iter().map(|s| s.at).collect();
    let near = sites
        .into_iter()
        .map(|s| (libm::hypot(s.at.x - p.x, s.at.y - p.y), s))
        .filter(|(d, _)| *d <= reach)
        .min_by(|a, b| a.0.total_cmp(&b.0));
    let Some((_, site)) = near else {
        return EndPlace {
            sites: points,
            ..EndPlace::free(p)
        };
    };
    let area = slide
        .element(&owner)
        .map_or(Rect::new(site.at.x, site.at.y, 0.0, 0.0), upright);
    EndPlace {
        at: site.at,
        glued: Some(GluedTo {
            key: owner,
            site,
            area,
        }),
        sites: points,
    }
}

/// Where the end of a line drawn from `start` goes with the pointer at `at`: with `held` (⇧) the
/// line is level, upright or at 45 degrees, whichever is nearest, and takes no site.
pub(super) fn line_end(
    slide: &dyn Answers,
    start: Point,
    at: (f64, f64),
    scale: f64,
    held: bool,
) -> EndPlace {
    if !held {
        return attach(slide, None, at, scale);
    }
    let (dx, dy) = (at.0 - start.x, at.1 - start.y);
    // The eighth of a turn the pointer lies in: level within 22.5 degrees, upright likewise.
    let steep = libm::tan(22.5_f64.to_radians());
    EndPlace::free(if dy.abs() <= dx.abs() * steep {
        Point::new(at.0, start.y)
    } else if dx.abs() <= dy.abs() * steep {
        Point::new(start.x, at.1)
    } else {
        let side = dx.abs().max(dy.abs());
        Point::new(start.x + side.copysign(dx), start.y + side.copysign(dy))
    })
}

//! How an element with a 3D format stands on its page: in its own scene or its group's, seen by the
//! camera in its own box and flipped there.

use typecore_draw::{Affine, DrawError, Point};
use typecore_model::resolve::{AppliedLine, AppliedShape, DrawingDefaults};

use super::painted::painted;
use crate::effects::{Body, InScene};
use crate::error::RenderError;
use crate::geometry::Geometry;
use crate::renderer::{GroupScene, Place};
use crate::spec::{FillSpec, OutlineSpec, Paints};
use crate::three_d::camera::Placing;
use crate::three_d::spec::ShapeSpec;
use crate::three_d::{self, ThreeD};
use crate::tones::RaisedTones;
use crate::transform::Frame;

/// How far apart two points stand that are one, in px.
const NOTHING: f64 = 1e-6;

/// An element in the scene it is drawn in.
pub(crate) struct Staged {
    /// The 3D format it is drawn with; `None` for one drawn flat.
    pub three_d: Option<ThreeD>,
    /// The map from its box to its parent's space. A 3D scene's camera sees an element flipped,
    /// and the picture is turned after it: this map places the picture unflipped. In a group's
    /// scene a group's flip mirrors the element the same way: this map mirrors it back, so that
    /// its map onto the page keeps its handedness.
    pub placed: Affine,
    /// Its frame as the camera sees it mirrored in its box.
    pub seen: Frame,
    /// Whether the scene is its own and not a group's.
    own: bool,
}

impl Staged {
    /// The element with the properties `applied` in `frame` at `place`.
    pub fn of(
        paints: &Paints<'_>,
        applied: &AppliedShape<'_>,
        place: &Place<'_>,
        frame: Frame,
    ) -> Result<Self, RenderError> {
        let unflipped = Frame {
            flip_h: false,
            flip_v: false,
            ..frame
        };
        let group_mirror = place.scene.is_some() && {
            let m = place.to_page.then(unflipped.affine()).matrix();
            m[0] * m[3] - m[1] * m[2] < 0.0
        };
        let picture = Frame {
            flip_h: group_mirror,
            ..unflipped
        }
        .affine();
        let three_d = match &place.scene {
            Some(group) => Some(three_d::spec::read_in_scene(
                paints,
                applied,
                &group.scene,
                group_placing(place.to_page.then(picture), frame, group),
            )?),
            None => three_d::read(paints, applied)?,
        };
        Ok(Self {
            placed: if three_d.is_some() {
                picture
            } else {
                frame.affine()
            },
            seen: Frame {
                flip_h: frame.flip_h != group_mirror,
                ..frame
            },
            three_d,
            own: place.scene.is_none(),
        })
    }

    /// `fill` and `outline`, the one `line` states, and what the scene lights of its own, in the
    /// `tones` an element in a 3D scene takes; as they are for one drawn flat.
    pub fn toned(
        &mut self,
        tones: Option<RaisedTones>,
        fill: FillSpec,
        outline: Option<OutlineSpec>,
        line: &AppliedLine<'_>,
    ) -> (FillSpec, Option<OutlineSpec>) {
        let (Some(tones), Some(three_d)) = (tones, self.three_d.as_mut()) else {
            return (fill, outline);
        };
        tones.scene(three_d);
        (tones.fill(fill), tones.outline(outline, line))
    }

    /// Leaves an element of `geometry` without the extrusion and the bevel of its format where
    /// PowerPoint does ([`FLAT_IN_THREE_D`]), and where there is nothing to raise: it `fills`
    /// nothing and its `line` has no width.
    pub fn keep_flat(&mut self, geometry: &Geometry, fills: bool, line: Option<&OutlineSpec>) {
        let flat = |preset| FLAT_IN_THREE_D.contains(&preset);
        let thinnest = !fills && line.is_some_and(|line| line.width <= 0.0);
        if let Some(three_d) = self.three_d.as_mut()
            && (thinnest || geometry.preset().is_some_and(flat))
        {
            three_d.shape = ShapeSpec::default();
        }
    }

    /// Has the camera of the element's own scene look at the middle of what the element, of
    /// `geometry`, paints flat ([`painted`]): its fill where it `fills`, and `line`, as wide as
    /// stated times the scale beside it. The camera of a group's scene looks at the group.
    pub fn look_at_painted(
        &mut self,
        geometry: &Geometry,
        fills: bool,
        line: Option<(&OutlineSpec, f64)>,
        defaults: &DrawingDefaults,
    ) -> Result<(), DrawError> {
        let (w, h) = (self.seen.w, self.seen.h);
        let Some(three_d) = self.three_d.as_mut().filter(|scene| scene.has_pivot(w, h)) else {
            return Ok(());
        };
        if !self.own {
            return Ok(());
        }
        // The corners of a solid are sharp whatever join its line states.
        let sharp = line
            .filter(|_| three_d.is_solid())
            .map(|(line, scale)| (three_d::whole(line, true), scale));
        let line = sharp.as_ref().map(|(line, scale)| (line, *scale)).or(line);
        let Some(shown) = painted(geometry, (w, h), fills, line, defaults)? else {
            return Ok(());
        };
        let middle = Point::new(shown.x + shown.width / 2.0, shown.y + shown.height / 2.0);
        let middle = self.seen.flip().apply(middle);
        let (x, y) = (middle.x - w / 2.0, middle.y - h / 2.0);
        if x.abs().max(y.abs()) > NOTHING {
            three_d.look_at((x, y));
        }
        Ok(())
    }

    /// The element as its effects take it in its scene, `flat` what it shows there flat; `None`
    /// for one drawn flat.
    pub fn in_scene(&self, flat: Body) -> Option<InScene> {
        self.three_d.as_ref().map(|three_d| InScene {
            flat,
            backdrop: three_d.backdrop(self.seen.w, self.seen.h),
            solid: three_d.is_solid(),
        })
    }
}

/// The presets PowerPoint draws under a 3D scene without their extrusion and bevel, their
/// own paths shading their sides: PowerPoint 16.113.4 for Mac drew `cube`, `can`, `bevel` and
/// `foldedCorner` flat under the scene's camera, and extruded and bevelled `rect`,
/// `roundRect`, `smileyFace`, `donut`, `flowChartMagneticDisk`, `star5`, `frame` and `plaque`
/// alike (`testing/powerpoint-probes/vrt-variants`, `three-d-presets`).
const FLAT_IN_THREE_D: &[&str] = &["cube", "can", "bevel", "foldedCorner"];

/// Where a shape whose box `to_page` maps onto the page stands in its
/// group's scene: the map's linear part, and the shape's centre relative
/// to the group's.
fn group_placing(to_page: Affine, frame: Frame, group: &GroupScene) -> Placing {
    // The group's turn is drawn after its camera, as a shape's own turn
    // is: the shapes stand in the scene as the unturned group holds them.
    // PowerPoint 16.114 drew a group turned 20 degrees under
    // `isometricTopUp` as the unturned group's picture turned
    // (`testing/powerpoint-probes/three-d-placement`, `group-rot-*`).
    let m = to_page.matrix();
    let c = to_page.apply(Point {
        x: frame.w / 2.0,
        y: frame.h / 2.0,
    });
    let turn = libm::atan2(m[1], m[0]);
    let (sin, cos) = (libm::sin(-turn), libm::cos(-turn));
    let back = |x: f64, y: f64| (cos * x - sin * y, sin * x + cos * y);
    let (a, b) = back(m[0], m[1]);
    let (cc, d) = back(m[2], m[3]);
    let (e, f) = back(c.x - group.centre.0, c.y - group.centre.1);
    Placing {
        xy: [a, b, cc, d, e, f],
        lift: 0.0,
    }
}

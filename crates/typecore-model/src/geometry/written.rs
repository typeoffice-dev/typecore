//! Edited paths written back: as a custom geometry (`a:custGeom`) as PowerPoint writes a shape
//! it made from a path, and in the authored form of a deck's `geometry` prop.

use typecore_ooxml::value as units;
use typecore_ooxml::{Unknown, Value};

use super::PathFill;
use super::points::{EditPart, EditPath, Point, Segment, whole};
use crate::schema::a;

impl EditPath {
    /// The edited paths as a custom geometry, as PowerPoint 16.114 writes a shape it made from a
    /// path (a merge, a freeform, an edit of points; `testing/powerpoint-probes/shape-editing`):
    /// no adjust values or handles; a pair of guides `csX<i>` and `csY<i>` for every point a
    /// command of the paths ends on (each move, line and curve end, in order), each the point's
    /// coordinate as a share of the shape's width or height (`*/ x w W`); a connection site at
    /// every such point, leaving at angle 0; the text rectangle the whole shape; and every path
    /// `width` by `height` with its coordinates rounded to whole units.
    #[must_use]
    pub fn to_custom_geometry(&self) -> a::CustomGeometry2D {
        let ends: Vec<(i64, i64)> = self
            .ends()
            .into_iter()
            .map(|p| (whole(p.0), whole(p.1)))
            .collect();
        let (gd, cxn) = site_guides(&ends, whole(self.width), whole(self.height));
        custom_geometry(
            gd,
            cxn,
            self.parts.iter().map(|part| self.path2d(part)).collect(),
        )
    }

    /// Every point a command of the paths ends on, in order.
    fn ends(&self) -> Vec<Point> {
        let mut out = Vec::new();
        for c in self.parts.iter().flat_map(|p| &p.contours) {
            out.push(c.start);
            out.extend(c.segments.iter().map(Segment::end));
        }
        out
    }

    fn path2d(&self, part: &EditPart) -> a::Path2D {
        let pt = |p: Point| a::AdjPoint2D {
            x: Some(units::AdjCoordinate::Emu(whole(p.0))),
            y: Some(units::AdjCoordinate::Emu(whole(p.1))),
            unknown: Unknown::default(),
        };
        let mut choice = Vec::new();
        for contour in &part.contours {
            choice.push(a::Path2DChoiceChoice::MoveTo(Box::new(a::Path2DMoveTo {
                pt: Some(Box::new(pt(contour.start))),
                unknown: Unknown::default(),
            })));
            for seg in &contour.segments {
                choice.push(match *seg {
                    Segment::Line { end } => {
                        a::Path2DChoiceChoice::LnTo(Box::new(a::Path2DLineTo {
                            pt: Some(Box::new(pt(end))),
                            unknown: Unknown::default(),
                        }))
                    }
                    Segment::Curve {
                        control1,
                        control2,
                        end,
                    } => a::Path2DChoiceChoice::CubicBezTo(Box::new(a::Path2DCubicBezierTo {
                        pt: vec![pt(control1), pt(control2), pt(end)],
                        unknown: Unknown::default(),
                    })),
                });
            }
            if contour.closed {
                choice.push(a::Path2DChoiceChoice::Close(Box::default()));
            }
        }
        a::Path2D {
            w: Some(units::Emu(whole(self.width))),
            h: Some(units::Emu(whole(self.height))),
            fill: fill_mode(part.fill),
            stroke: (!part.stroke).then_some(false),
            extrusion_ok: (!part.extrusion_ok).then_some(false),
            choice,
            unknown: Unknown::default(),
        }
    }

    /// The edited paths in the authored form of a custom geometry (`{ paths }`): each path's
    /// size and its commands (`M`, `L`, `C`, `Z`) in whole units.
    #[must_use]
    pub fn to_authored(&self) -> Vec<AuthoredPath> {
        let (w, h) = (whole(self.width), whole(self.height));
        self.parts
            .iter()
            .map(|part| {
                let mut d = Vec::new();
                let p = |q: Point| format!("{} {}", whole(q.0), whole(q.1));
                for contour in &part.contours {
                    d.push(format!("M {}", p(contour.start)));
                    for seg in &contour.segments {
                        d.push(match *seg {
                            Segment::Line { end } => format!("L {}", p(end)),
                            Segment::Curve {
                                control1,
                                control2,
                                end,
                            } => format!("C {} {} {}", p(control1), p(control2), p(end)),
                        });
                    }
                    if contour.closed {
                        d.push("Z".to_owned());
                    }
                }
                AuthoredPath {
                    width: w,
                    height: h,
                    d: d.join(" "),
                    fill: part.fill,
                    stroke: part.stroke,
                }
            })
            .collect()
    }
}

/// One path of a custom geometry in its authored form, as a deck writes it in a `geometry`
/// prop's `paths`.
#[derive(Debug, Clone, PartialEq)]
pub struct AuthoredPath {
    pub width: i64,
    pub height: i64,
    pub d: String,
    pub fill: PathFill,
    pub stroke: bool,
}

impl PathFill {
    /// The token a path's `@fill` states it by, as the authored form writes it too; none for
    /// `norm`, which is the default.
    #[must_use]
    pub fn token(self) -> Option<String> {
        fill_mode(self).map(|mode| mode.format())
    }
}

/// A path's `@fill` as written: none for `norm`, which is the default.
pub(crate) fn fill_mode(fill: PathFill) -> Option<a::PathFillMode> {
    match fill {
        PathFill::Norm => None,
        PathFill::None => Some(a::PathFillMode::None),
        PathFill::Lighten => Some(a::PathFillMode::Lighten),
        PathFill::LightenLess => Some(a::PathFillMode::LightenLess),
        PathFill::Darken => Some(a::PathFillMode::Darken),
        PathFill::DarkenLess => Some(a::PathFillMode::DarkenLess),
    }
}

/// The guides that place the connection site of the `i`-th point a geometry's commands end on, `at`
/// in a path of `size`, as PowerPoint 16.114 writes them: the names `csX<i>` and `csY<i>` and the
/// formulas that make each coordinate a share of the shape's width or height (`*/ x w W`).
#[must_use]
pub fn site_guide(i: usize, at: (i64, i64), size: (i64, i64)) -> [(String, String); 2] {
    [
        (format!("csX{i}"), format!("*/ {} w {}", at.0, size.0)),
        (format!("csY{i}"), format!("*/ {} h {}", at.1, size.1)),
    ]
}

/// The guides and connection sites PowerPoint writes for the points a geometry's commands end
/// on: a pair for every point ([`site_guide`]) and a connection site at it leaving at angle 0.
pub(crate) fn site_guides(
    ends: &[(i64, i64)],
    w: i64,
    h: i64,
) -> (Vec<a::GeomGuide>, Vec<a::ConnectionSite>) {
    let guide = |n: &str| Some(units::AdjCoordinate::Guide(n.to_owned()));
    let mut gd = Vec::with_capacity(ends.len() * 2);
    let mut cxn = Vec::with_capacity(ends.len());
    for (i, p) in ends.iter().enumerate() {
        let guides = site_guide(i, *p, (w, h));
        cxn.push(a::ConnectionSite {
            ang: Some("0".to_owned()),
            pos: Some(Box::new(a::AdjPoint2D {
                x: guide(&guides[0].0),
                y: guide(&guides[1].0),
                unknown: Unknown::default(),
            })),
            unknown: Unknown::default(),
        });
        gd.extend(guides.map(|(name, fmla)| a::GeomGuide {
            name: Some(name),
            fmla: Some(fmla),
            unknown: Unknown::default(),
        }));
    }
    (gd, cxn)
}

/// A custom geometry of `paths` with the guides and connection sites given, no adjust values
/// or handles, and the whole shape as its text rectangle.
pub(crate) fn custom_geometry(
    gd: Vec<a::GeomGuide>,
    cxn: Vec<a::ConnectionSite>,
    paths: Vec<a::Path2D>,
) -> a::CustomGeometry2D {
    let guide = |n: &str| Some(units::AdjCoordinate::Guide(n.to_owned()));
    a::CustomGeometry2D {
        av_lst: Some(Box::default()),
        gd_lst: Some(Box::new(a::GeomGuideList {
            gd,
            unknown: Unknown::default(),
        })),
        ah_lst: Some(Box::default()),
        cxn_lst: Some(Box::new(a::ConnectionSiteList {
            cxn,
            unknown: Unknown::default(),
        })),
        rect: Some(Box::new(a::GeomRect {
            l: guide("l"),
            t: guide("t"),
            r: guide("r"),
            b: guide("b"),
            unknown: Unknown::default(),
        })),
        path_lst: Some(Box::new(a::Path2DList {
            path: paths,
            unknown: Unknown::default(),
        })),
        unknown: Unknown::default(),
    }
}

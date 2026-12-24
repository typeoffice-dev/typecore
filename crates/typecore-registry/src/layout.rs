//! Layout props: what `Box` and a part's root take as a layout container, and what every
//! element inside a container takes as an item, each mirroring one field of taffy's
//! `Style`; and the identities of a part's layout tree.
//!
//! A value is CSS syntax with authored lengths and is read by taffy's own parser through
//! `typecore_layout::css`; a bare number is EMU. CSS shorthands taffy's parser does not
//! take (`padding`, `margin` and `inset` with one to four values, `gap` with one or two,
//! `gridRow` and `gridColumn` as `start / end`, `gridTemplateAreas` as quoted rows) are
//! split here.

use std::any::Any;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::str::FromStr;
use std::sync::Arc;

use typecore_layout::css::{CssError, parse};
use typecore_layout::taffy::{
    AlignContent, AlignItems, BoxSizing, Clear, Contain, Dimension, Direction, Display,
    FlexDirection, FlexWrap, Float, GridAutoFlow, GridAutoTracks, GridPlacement, GridTemplateArea,
    GridTemplateAreas, GridTemplateComponent, GridTemplateTracks, LengthPercentage,
    LengthPercentageAuto, Line, ParseError, Position, Rect, Size, Style,
};
use typecore_layout::{LayoutNode, NodeKind};

use crate::diagnostic::Site;
use crate::node::{Prop, Source};
use crate::part::{PartId, PartKind, PartOrder};

/// The layout container component.
pub const BOX: &str = "Box";

/// Props a layout container takes: `Box`, and the components of a part's root.
pub const CONTAINER_PROPS: &[&str] = &[
    "display",
    "flexDirection",
    "flexWrap",
    "flexLineCount",
    "alignItems",
    "justifyItems",
    "alignContent",
    "justifyContent",
    "gap",
    "padding",
    "gridTemplateColumns",
    "gridTemplateRows",
    "gridTemplateAreas",
    "gridAutoColumns",
    "gridAutoRows",
    "gridAutoFlow",
    "direction",
    "contain",
];

/// Props every element inside a container takes. `anchor` is not a style field: it names
/// the element an out-of-flow element is placed against.
pub const ITEM_PROPS: &[&str] = &[
    "position",
    "inset",
    "width",
    "height",
    "minWidth",
    "minHeight",
    "maxWidth",
    "maxHeight",
    "aspectRatio",
    "boxSizing",
    "margin",
    "flexGrow",
    "flexShrink",
    "flexBasis",
    "alignSelf",
    "justifySelf",
    "gridRow",
    "gridColumn",
    "float",
    "clear",
    "anchor",
];

/// The TypeScript type of a layout prop's value.
pub fn ts_type(name: &str) -> &'static str {
    match name {
        "display" => r#""flex" | "grid" | "block" | "flow-root""#,
        "position" => r#""static" | "relative" | "absolute" | "fixed""#,
        "flexDirection" => r#""row" | "column" | "row-reverse" | "column-reverse""#,
        "flexWrap" => r#""nowrap" | "wrap" | "wrap-reverse" | "balance" | "balance-reverse""#,
        "float" => r#""left" | "right" | "none""#,
        "clear" => r#""left" | "right" | "both" | "none""#,
        "direction" => r#""ltr" | "rtl""#,
        "boxSizing" => r#""border-box" | "content-box""#,
        "contain" => r#""none" | "layout""#,
        "gridAutoFlow" => r#""row" | "column" | "row dense" | "column dense""#,
        "alignItems" | "justifyItems" | "alignSelf" | "justifySelf" => {
            r#""start" | "end" | "flex-start" | "flex-end" | "center" | "baseline" | "stretch""#
        }
        "alignContent" | "justifyContent" => {
            r#""start" | "end" | "flex-start" | "flex-end" | "center" | "stretch" | "space-between" | "space-evenly" | "space-around""#
        }
        "flexGrow" | "flexShrink" | "flexLineCount" => "number",
        "aspectRatio" => "number | `${number} / ${number}`",
        "anchor" => "string",
        "width" | "height" | "flexBasis" => "LayoutLength | \"auto\"",
        "minWidth" | "minHeight" | "maxWidth" | "maxHeight" => "LayoutLength | \"auto\"",
        // Shorthands, track lists, placements and areas are CSS strings.
        _ => "LayoutLength | (string & {})",
    }
}

/// A layout node's identity: where it was written and its JSX key, with its path in the
/// part's layout tree, which tells apart the nodes one JSX element makes in a loop.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PlanKey {
    pub source: Option<Source>,
    pub key: Option<String>,
    pub path: Vec<usize>,
}

/// The kind of shape-tree element a leaf is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElementKind {
    Shape,
    Picture,
    Frame,
    Connector,
    Group,
}

/// A laid-out element: where it is in the part's shape tree (indices into the tree's
/// children, then into a group's) and what it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    pub location: Vec<usize>,
    pub kind: ElementKind,
}

/// A plan node's layout props as the source states them, in the order they apply.
///
/// The plan keeps the props rather than the `taffy::Style` they make, which a thread cannot
/// share, so a built plan can move to another thread; [`PlanStyle::style`] makes the style
/// when the node is laid out. A value [`apply`] refuses is never held.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlanStyle {
    props: Vec<(String, Prop)>,
}

impl PlanStyle {
    /// Adds `value` for `name`, applied after the props held; a value [`apply`] refuses is
    /// answered and not held.
    pub fn set(&mut self, name: &str, value: Prop) -> Result<(), String> {
        apply(&mut Style::default(), name, &value)?;
        self.props.push((name.to_owned(), value));
        Ok(())
    }

    /// The props held, in the order they apply.
    #[must_use]
    pub fn props(&self) -> &[(String, Prop)] {
        &self.props
    }

    /// The taffy style the props make.
    #[must_use]
    pub fn style(&self) -> Style {
        let mut style = Style::default();
        for (name, value) in &self.props {
            // `set` holds only values `apply` takes, and `apply` reads nothing but the value.
            if let Err(e) = apply(&mut style, name, value) {
                unreachable!("a held layout prop is refused: {e}");
            }
        }
        style
    }
}

/// A node of a part's layout tree as the plan keeps it.
pub type PlanNode = LayoutNode<PlanKey, Element, PlanStyle>;

/// Where the ends of a routed connector that name no shape stand, start first: points in EMU, in
/// the space of the group that holds the connector.
pub type FreeEnds = [Option<(i64, i64)>; 2];

/// One part's layout tree, where each `Box` was written, where each `Box` written as a group
/// (`group`) is in the part's shape tree, the area of the product each `Box` with an `area` takes
/// its frame from, the shapes that ask the build to fit their text, the connectors it routes and
/// the sketched shapes whose size it sets. A part with no `Box` and no such element has none.
#[derive(Debug, Clone, PartialEq)]
pub struct PartPlan {
    pub part: PartId,
    pub root: PlanNode,
    /// Where each `Box` was written, as [`ShapeSite`](crate::sites::ShapeSite) says it of a
    /// shape-tree element: an edit of a `Box`'s props is placed by it.
    pub boxes: BTreeMap<PlanKey, Site>,
    pub groups: BTreeMap<PlanKey, Vec<usize>>,
    pub areas: BTreeMap<PlanKey, PlanArea>,
    /// The shapes at the top of the part's shape tree, by location, that ask the build to
    /// fit their text (`autofit`): the build fits these after a text change, and keeps every
    /// autofit value the source states elsewhere.
    pub fits: BTreeSet<Vec<usize>>,
    /// The connectors, by location in the part's shape tree, that say where both ends stand (at
    /// a connection site of a shape or at a point) and state no frame: the build routes each
    /// once every frame of the part is written, and keeps the frame any other connector states.
    /// The element holds the shapes its ends name, and the points stand here.
    pub routes: BTreeMap<Vec<usize>, FreeEnds>,
    /// The shapes, by location in the part's shape tree, whose line asks for a sketch
    /// (`line.sketch`) and whose size the build sets or that state none: leaves of `root`,
    /// shapes in `fits`, and shapes taking their frame from the part they inherit from. The
    /// build writes their sketched paths once their frames are written; every other sketched
    /// shape is written with its path at the size it states.
    pub sketches: BTreeSet<Vec<usize>>,
}

impl PartPlan {
    /// The layout tree with each node's taffy style made from its props, ready to lay out.
    #[must_use]
    pub fn tree(&self) -> LayoutNode<PlanKey, Element> {
        self.root.map_style(&mut PlanStyle::style)
    }

    /// The `Box` or the root at `path` in the layout tree; `None` for a path that names a leaf
    /// or nothing.
    #[must_use]
    pub fn container_at(&self, path: &[usize]) -> Option<&PlanNode> {
        let mut node = &self.root;
        for index in path {
            node = node.children().get(*index)?;
        }
        matches!(node.kind, NodeKind::Container(_)).then_some(node)
    }

    /// Where a module writes the `Box` keyed `key`; `None` for the root and for a `Box` a library
    /// component makes, whose elements stand where the component is called.
    #[must_use]
    pub fn written_box(&self, key: &PlanKey) -> Option<&Site> {
        self.boxes.get(key).filter(|site| {
            let steps = site.element.as_ref().map(|e| &e.path.0);
            steps
                .and_then(|steps| steps.last())
                .is_some_and(|step| step.component == BOX)
        })
    }

    /// Where the node `node` of the layout tree is drawn in the part's shape tree: an element,
    /// or a `Box` written as a group. `None` for a `Box` nothing is drawn for.
    #[must_use]
    pub fn drawn_at<'p>(&'p self, node: &'p PlanNode) -> Option<&'p [usize]> {
        match &node.kind {
            NodeKind::Leaf(element) => Some(&element.location),
            NodeKind::Container(_) => self.groups.get(&node.key).map(Vec::as_slice),
        }
    }

    /// The node of the layout tree drawn at `location` of the part's shape tree; `None` for an
    /// element no layout places.
    #[must_use]
    pub fn at_location(&self, location: &[usize]) -> Option<&PlanNode> {
        let mut stack = vec![&self.root];
        while let Some(node) = stack.pop() {
            if self.drawn_at(node) == Some(location) {
                return Some(node);
            }
            stack.extend(node.children());
        }
        None
    }

    /// Whether the plan is the one of the part of `kind` keyed `key`.
    #[must_use]
    pub fn of(&self, kind: PartKind, key: &str) -> bool {
        self.part.kind == kind && *self.part.key == *key
    }
}

/// Every part's layout tree, in the order the product lays its parts out.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LayoutPlan {
    /// Each part's plan, shared with the builds that made it.
    pub parts: Vec<Arc<PartPlan>>,
}

impl LayoutPlan {
    /// The plan of the unit of `kind` keyed `key`, one of `order`'s units: the plans of the
    /// units stand after every other part's plan, in `order`, so the plan is found by the
    /// unit's position, without a walk of the plans.
    #[must_use]
    pub fn part(&self, order: &PartOrder, kind: PartKind, key: &str) -> Option<&Arc<PartPlan>> {
        self.parts.get(self.place(order, kind, key)?)
    }

    /// The place among [`LayoutPlan::parts`] of the plan [`LayoutPlan::part`] answers.
    #[must_use]
    pub fn place(&self, order: &PartOrder, kind: PartKind, key: &str) -> Option<usize> {
        let at = order.position(kind, key)?;
        let first = self.parts.partition_point(|p| {
            order
                .position(p.part.kind, &p.part.key)
                .is_none_or(|q| q < at)
        });
        self.parts
            .get(first)
            .is_some_and(|p| p.of(kind, key))
            .then_some(first)
    }
}

/// The area a `Box` takes its frame from, as the product names it (a placeholder of the
/// layout a page inherits, by its type and index), shared and compared by value. The product
/// reads its own value back ([`PlanArea::get`]).
#[derive(Clone)]
pub struct PlanArea(Arc<dyn AreaValue>);

/// A product's value of an area: any value that compares by equality, read back by its type.
pub trait AreaValue: Any + Send + Sync + fmt::Debug {
    /// Whether `other` is a value of the same type equal to this one.
    fn same(&self, other: &dyn AreaValue) -> bool;
    /// The value, to read back by its type.
    fn as_any(&self) -> &dyn Any;
}

impl<T: Any + Send + Sync + fmt::Debug + PartialEq> AreaValue for T {
    fn same(&self, other: &dyn AreaValue) -> bool {
        other.as_any().downcast_ref::<T>() == Some(self)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl PlanArea {
    /// The area `value` names.
    pub fn new(value: impl AreaValue) -> Self {
        PlanArea(Arc::new(value))
    }

    /// The product's value, when it is a `T`.
    #[must_use]
    pub fn get<T: Any>(&self) -> Option<&T> {
        self.0.as_any().downcast_ref::<T>()
    }
}

impl PartialEq for PlanArea {
    fn eq(&self, other: &Self) -> bool {
        self.0.same(&*other.0)
    }
}

impl fmt::Debug for PlanArea {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// Whether `name` is a container prop.
pub fn is_container_prop(name: &str) -> bool {
    CONTAINER_PROPS.contains(&name)
}

/// Whether `name` is an item prop.
pub fn is_item_prop(name: &str) -> bool {
    ITEM_PROPS.contains(&name)
}

/// Sets the style field `name` names from `value`.
pub fn apply(style: &mut Style, name: &str, value: &Prop) -> Result<(), String> {
    let text = |what: &str| match value {
        Prop::String(s) => Ok(s.clone()),
        Prop::Number(n) => Ok(format!("{n}emu")),
        _ => Err(format!("{name} is {what}")),
    };
    let keyword = || match value {
        Prop::String(s) => Ok(s.clone()),
        _ => Err(format!("{name} is a keyword")),
    };
    let number = || match value {
        Prop::Number(n) if n.is_finite() => Ok(*n as f32),
        Prop::String(s) => s
            .trim()
            .parse::<f32>()
            .map_err(|_| format!("{name} is a number, not {s:?}")),
        _ => Err(format!("{name} is a number")),
    };
    let css = |e: CssError| format!("{name}: {e}");
    match name {
        "display" => {
            let display: Display = parse(&keyword()?).map_err(css)?;
            if display == Display::None {
                return Err("display: none has no PPTX form; leave the element out".into());
            }
            style.display = display;
        }
        "flexDirection" => {
            style.flex_direction = parse::<FlexDirection>(&keyword()?).map_err(css)?
        }
        "flexWrap" => style.flex_wrap = parse::<FlexWrap>(&keyword()?).map_err(css)?,
        "flexLineCount" => {
            let n = number()?;
            if !(n >= 1.0 && n.fract() == 0.0 && n <= f32::from(u16::MAX)) {
                return Err(format!(
                    "flexLineCount is a whole number of lines from 1, not {n}"
                ));
            }
            style.flex_line_count = n as u16;
        }
        "alignItems" => style.align_items = parse::<AlignItems>(&keyword()?).map_err(css)?,
        "justifyItems" => style.justify_items = parse::<AlignItems>(&keyword()?).map_err(css)?,
        "alignContent" => style.align_content = parse::<AlignContent>(&keyword()?).map_err(css)?,
        "justifyContent" => {
            style.justify_content = parse::<AlignContent>(&keyword()?).map_err(css)?
        }
        "gap" => {
            let parts = sides::<LengthPercentage>(&text("a length")?, 2).map_err(css)?;
            // `gap: row column`; one value is both.
            let (row, column) = (parts[0], *parts.get(1).unwrap_or(&parts[0]));
            style.gap = Size {
                width: column,
                height: row,
            };
        }
        "padding" => style.padding = rect(sides(&text("a length")?, 4).map_err(css)?),
        "gridTemplateColumns" | "gridTemplateRows" => {
            let tracks: GridTemplateTracks<String, GridTemplateComponent<String>> =
                parse(&text("a track list")?).map_err(css)?;
            if name == "gridTemplateColumns" {
                style.grid_template_columns = tracks.tracks;
                style.grid_template_column_names = tracks.line_names;
            } else {
                style.grid_template_rows = tracks.tracks;
                style.grid_template_row_names = tracks.line_names;
            }
        }
        "gridTemplateAreas" => style.grid_template_areas = Some(areas(&keyword()?)?),
        "gridAutoColumns" => {
            style.grid_auto_columns = parse::<GridAutoTracks>(&text("a track list")?)
                .map_err(css)?
                .0
        }
        "gridAutoRows" => {
            style.grid_auto_rows = parse::<GridAutoTracks>(&text("a track list")?)
                .map_err(css)?
                .0
        }
        "gridAutoFlow" => style.grid_auto_flow = parse::<GridAutoFlow>(&keyword()?).map_err(css)?,
        "direction" => style.direction = parse::<Direction>(&keyword()?).map_err(css)?,
        "contain" => {
            let contain: Contain = parse(&keyword()?).map_err(css)?;
            if contain != Contain::NONE && contain != Contain::LAYOUT {
                return Err(
                    "contain takes none or layout; paint containment clips, which PPTX cannot"
                        .into(),
                );
            }
            style.contain = contain;
        }
        "position" => {
            let position: Position = parse(&keyword()?).map_err(css)?;
            if position == Position::Sticky {
                return Err("position: sticky needs scrolling, which a page does not do".into());
            }
            style.position = position;
        }
        "inset" => style.inset = rect(sides(&text("a length")?, 4).map_err(css)?),
        "margin" => style.margin = rect(sides(&text("a length")?, 4).map_err(css)?),
        "width" => style.size.width = parse::<Dimension>(&text("a length")?).map_err(css)?,
        "height" => style.size.height = parse::<Dimension>(&text("a length")?).map_err(css)?,
        "minWidth" => {
            style.min_size.width = parse::<LengthPercentageAuto>(&text("a length")?).map_err(css)?
        }
        "minHeight" => {
            style.min_size.height =
                parse::<LengthPercentageAuto>(&text("a length")?).map_err(css)?
        }
        "maxWidth" => {
            style.max_size.width = parse::<LengthPercentageAuto>(&text("a length")?).map_err(css)?
        }
        "maxHeight" => {
            style.max_size.height =
                parse::<LengthPercentageAuto>(&text("a length")?).map_err(css)?
        }
        "aspectRatio" => style.aspect_ratio = Some(aspect_ratio(value)?),
        "boxSizing" => style.box_sizing = parse::<BoxSizing>(&keyword()?).map_err(css)?,
        "flexGrow" => style.flex_grow = number()?,
        "flexShrink" => style.flex_shrink = number()?,
        "flexBasis" => style.flex_basis = parse::<Dimension>(&text("a length")?).map_err(css)?,
        "alignSelf" => style.align_self = Some(parse::<AlignItems>(&keyword()?).map_err(css)?),
        "justifySelf" => style.justify_self = Some(parse::<AlignItems>(&keyword()?).map_err(css)?),
        "gridRow" => style.grid_row = line(&text("a grid placement")?).map_err(css)?,
        "gridColumn" => style.grid_column = line(&text("a grid placement")?).map_err(css)?,
        "float" => style.float = parse::<Float>(&keyword()?).map_err(css)?,
        "clear" => style.clear = parse::<Clear>(&keyword()?).map_err(css)?,
        other => return Err(format!("{other} is not a layout prop")),
    }
    Ok(())
}

/// One to `max` space-separated values, each read on its own.
fn sides<T>(value: &str, max: usize) -> Result<Vec<T>, CssError>
where
    T: FromStr<Err = ParseError> + Copy,
{
    let parts: Vec<&str> = value.split_whitespace().collect();
    if parts.is_empty() || parts.len() > max {
        return Err(CssError {
            value: value.to_owned(),
            reason: format!("one to {max} values"),
        });
    }
    parts.into_iter().map(parse::<T>).collect()
}

/// CSS's one-to-four value order: top, right, bottom, left, each missing side taking its
/// opposite.
fn rect<T: Copy>(v: Vec<T>) -> Rect<T> {
    let top = v[0];
    let right = *v.get(1).unwrap_or(&top);
    let bottom = *v.get(2).unwrap_or(&top);
    let left = *v.get(3).unwrap_or(&right);
    Rect {
        left,
        right,
        top,
        bottom,
    }
}

/// `start / end`, or `start` alone with an automatic end.
fn line(value: &str) -> Result<Line<GridPlacement<String>>, CssError> {
    let (start, end) = match value.split_once('/') {
        Some((s, e)) => (s.trim(), Some(e.trim())),
        None => (value.trim(), None),
    };
    Ok(Line {
        start: parse(start)?,
        end: match end {
            Some(e) => parse(e)?,
            None => GridPlacement::Auto,
        },
    })
}

/// `"16 / 9"`, `"1.5"` or a number.
fn aspect_ratio(value: &Prop) -> Result<f32, String> {
    let ratio = match value {
        Prop::Number(n) => *n,
        Prop::String(s) => match s.split_once('/') {
            Some((w, h)) => {
                let w: f64 = w.trim().parse().map_err(|_| format!("aspectRatio {s:?}"))?;
                let h: f64 = h.trim().parse().map_err(|_| format!("aspectRatio {s:?}"))?;
                w / h
            }
            None => s.trim().parse().map_err(|_| format!("aspectRatio {s:?}"))?,
        },
        _ => return Err("aspectRatio is a number or \"w / h\"".into()),
    };
    if ratio.is_finite() && ratio > 0.0 {
        Ok(ratio as f32)
    } else {
        Err(format!("aspectRatio is positive, not {ratio}"))
    }
}

/// `gridTemplateAreas`: quoted rows of names, `.` for an unnamed cell, every row as wide
/// as the first, every name a rectangle.
fn areas(value: &str) -> Result<GridTemplateAreas<String>, String> {
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut rest = value.trim();
    while !rest.is_empty() {
        let quote = rest.chars().next().filter(|c| *c == '"' || *c == '\'');
        let Some(q) = quote else {
            return Err(format!(
                "gridTemplateAreas rows are quoted strings: {value:?}"
            ));
        };
        let body = &rest[1..];
        let end = body
            .find(q)
            .ok_or_else(|| format!("gridTemplateAreas has an unclosed row: {value:?}"))?;
        rows.push(body[..end].split_whitespace().map(str::to_owned).collect());
        rest = body[end + 1..].trim_start();
    }
    let columns = rows.first().map_or(0, Vec::len);
    if rows.is_empty() || columns == 0 || rows.iter().any(|r| r.len() != columns) {
        return Err(format!(
            "gridTemplateAreas rows are non-empty and equally wide: {value:?}"
        ));
    }
    let mut found: Vec<GridTemplateArea<String>> = Vec::new();
    for (r, row) in rows.iter().enumerate() {
        for (c, name) in row.iter().enumerate() {
            if name.chars().all(|ch| ch == '.') {
                continue;
            }
            // Grid lines are numbered from 1.
            let (r, c) = (r as u16 + 1, c as u16 + 1);
            match found.iter_mut().find(|a| &a.name == name) {
                Some(area) => {
                    area.row_start = area.row_start.min(r);
                    area.row_end = area.row_end.max(r + 1);
                    area.column_start = area.column_start.min(c);
                    area.column_end = area.column_end.max(c + 1);
                }
                None => found.push(GridTemplateArea {
                    name: name.clone(),
                    row_start: r,
                    row_end: r + 1,
                    column_start: c,
                    column_end: c + 1,
                }),
            }
        }
    }
    for area in &found {
        for r in area.row_start..area.row_end {
            for c in area.column_start..area.column_end {
                if rows[usize::from(r - 1)][usize::from(c - 1)] != area.name {
                    return Err(format!(
                        "gridTemplateAreas: {:?} is not a rectangle",
                        area.name
                    ));
                }
            }
        }
    }
    Ok(GridTemplateAreas {
        areas: found,
        row_count: rows.len() as u16,
        column_count: columns as u16,
    })
}

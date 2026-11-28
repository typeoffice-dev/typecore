//! Layout props: what `Box` and a part's root take as a layout container, and what every
//! element inside a container takes as an item, each mirroring one field of taffy's
//! `Style`; and the identities of a part's layout tree.
//!
//! A value is CSS syntax with authored lengths and is read by taffy's own parser through
//! `slideglance_layout::css`; a bare number is EMU. CSS shorthands taffy's parser does not
//! take (`padding`, `margin` and `inset` with one to four values, `gap` with one or two,
//! `gridRow` and `gridColumn` as `start / end`, `gridTemplateAreas` as quoted rows) are
//! split here.

use std::str::FromStr;

use slideglance_layout::css::{CssError, parse};
use slideglance_layout::taffy::{
    AlignContent, AlignItems, BoxSizing, Clear, Contain, Dimension, Direction, Display,
    FlexDirection, FlexWrap, Float, GridAutoFlow, GridAutoTracks, GridPlacement, GridTemplateArea,
    GridTemplateAreas, GridTemplateComponent, GridTemplateTracks, LengthPercentage,
    LengthPercentageAuto, Line, ParseError, Position, Rect, Size, Style,
};

use crate::node::{Prop, Source};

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
                return Err("position: sticky needs scrolling, which a slide does not do".into());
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

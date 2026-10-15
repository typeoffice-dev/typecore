//! Measures and alignments: OMML's twips, justifications and spacing rules as MathML
//! attribute values.

use super::*;

/// The MathML `align` of an equation array's `m:baseJc`.
///
/// PowerPoint 16.113 sets an equation array on its first row for `top`
/// and on its last for `bot`; `bottom`, the schema's own spelling, which
/// it reads as `bot` on a matrix, `inline` and `center` all centre an
/// array on the axis (math.pptx slide 7).
pub(super) fn array_alignment(value: &str) -> Option<&'static str> {
    match value {
        "top" => Some("top"),
        "bot" => Some("bottom"),
        "center" | "bottom" | "inline" => Some("center"),
        _ => None,
    }
}

/// The MathML `align` of an `ST_YAlign` vertical justification.
pub(super) fn vertical_alignment(value: &str) -> Option<&'static str> {
    match value {
        "inline" => Some("baseline"),
        "top" => Some("top"),
        "center" => Some("center"),
        // PowerPoint reads `bot` as `bottom`.
        "bottom" | "bot" => Some("bottom"),
        // `inside` and `outside` are relative to the page's binding edge,
        // which MathML knows nothing about.
        _ => None,
    }
}

/// The MathML `columnalign` of an `ST_XAlign` horizontal justification.
pub(super) fn horizontal_alignment(value: Option<&str>) -> &'static str {
    match value {
        Some("left") => "left",
        Some("right") => "right",
        // `inside` and `outside` are relative to the page's binding edge,
        // and a matrix column with no justification of its own is centred.
        _ => "center",
    }
}

/// `m:rSp` read by `m:rSpRule`, as the spacing between a table's rows.
pub(super) fn row_spacing(pr: Option<Node<'_, '_>>) -> Result<Option<String>, MathError> {
    measure(val(pr, "m:rSpRule"), val(pr, "m:rSp"), "m:rSp")
}

/// The spacing between a matrix's columns: the gap of `m:cGp` read by
/// `m:cGpRule`, or the plain minimum spacing of `m:cSp` when no gap rule
/// is given.
pub(super) fn column_spacing(pr: Option<Node<'_, '_>>) -> Result<Option<String>, MathError> {
    if let Some(gap) = measure(val(pr, "m:cGpRule"), val(pr, "m:cGp"), "m:cGp")? {
        return Ok(Some(gap));
    }
    measure(None, val(pr, "m:cSp"), "m:cSp")
}

/// A spacing measure read by its `ST_SpacingRule`.
///
/// Rules 0, 1 and 2 are the single, one-and-a-half and double line
/// spacings, which need no value of their own; rule 3 reads the value as
/// twips, and rule 4 as a count of half-lines, half an em each. A value
/// with no rule beside it, which is how `m:cSp` is written, is twips.
pub(super) fn measure(
    rule: Option<&str>,
    value: Option<&str>,
    name: &str,
) -> Result<Option<String>, MathError> {
    match rule {
        Some("0") => return Ok(Some("0em".to_string())),
        Some("1") => return Ok(Some("0.5em".to_string())),
        Some("2") => return Ok(Some("1em".to_string())),
        // Rules 3 and 4, and a value with no rule beside it, are read from
        // the value below.
        _ => {}
    }
    let Some(raw) = value else {
        return Ok(None);
    };
    let raw = raw.trim();
    let count: f64 = raw
        .parse()
        .map_err(|_| MathError::Xml(format!("{name} m:val=\"{raw}\" is not a measure")))?;
    if rule == Some("4") {
        return Ok(Some(format!("{}em", count / 2.0)));
    }
    Ok(Some(points(count)))
}

/// An `ST_TwipsMeasure` setting as a CSS length.
pub(super) fn twips(
    pr: Option<Node<'_, '_>>,
    qualified: &str,
) -> Result<Option<String>, MathError> {
    let Some(raw) = val(pr, qualified) else {
        return Ok(None);
    };
    let raw = raw.trim();
    // `ST_TwipsMeasure` is either a positive universal measure carrying its
    // own unit, which CSS spells the same way, or a bare count of twentieths
    // of a point.
    if raw.ends_with(|ch: char| ch.is_ascii_alphabetic()) {
        return Ok(Some(raw.to_string()));
    }
    let count: f64 = raw.parse().map_err(|_| {
        MathError::Xml(format!(
            "{qualified} m:val=\"{raw}\" is not a twips measure"
        ))
    })?;
    Ok(Some(points(count)))
}

/// Twentieths of a point as a CSS length in points.
pub(super) fn points(twips: f64) -> String {
    format!("{}pt", twips / 20.0)
}

/// `"true"` or `"false"`, for an attribute MathML spells that way.
pub(super) fn boolean(value: bool) -> &'static str {
    if value { "true" } else { "false" }
}

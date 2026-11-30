//! Sizing the fences of an OMML delimiter (`m:d`) the way PowerPoint does.
//!
//! The layout engine grows a fence to cover its row's box symmetrically
//! about the math axis, so content that reaches further on one side of
//! the axis than the other gets a fence taller than PowerPoint draws, and
//! the engine never lets a fence fall short of what it covers. So before
//! the engine sees a row the OMML converter marked with
//! [`DELIMITER_CLASS`], the row's content is typeset on its own through
//! the same entry point as the whole equation, and each growing fence is
//! given the height PowerPoint asks of it as both its `minsize` and its
//! `maxsize`. The engine then takes the smallest variant of the fence
//! that reaches that height and centres it on the axis, which is what
//! PowerPoint draws.
//!
//! The rule, measured in PowerPoint (Cambria Math at 20pt and 40pt,
//! around digits, letters with scripts, fractions, nested fractions and
//! matrices of one to four rows):
//!
//! - The height covered is the content's ink, from its highest point to
//!   its lowest, not its extent about the axis.
//! - A fence is the smallest variant at least [`FACTOR`] of that height
//!   or at least that height less [`SHORTFALL_EM`], whichever asks less.
//! - Every fence, stretched or not, is centred on the math axis.
//! - The fences' advance boxes abut the content's; a closing fence after
//!   a glyph with an italic correction, such as an italic `x`, stands off
//!   by that correction, which [`super::italic`] writes after the letter.

use std::ops::Range;

use roxmltree::{Document, Node};

use super::{Drawable, MathFace, TypesetOptions, typeset_mathml_with};
use crate::MathError;

/// The class token the OMML converter puts on the `<mrow>` of an `m:d`.
pub const DELIMITER_CLASS: &str = "omml-delimiter";

/// The least fraction of the content's ink height a fence may cover:
/// measured between 0.8905 (a 74.34pt fence refused for 83.48pt of ink)
/// and 0.9058 (the same fence taken for 82.07pt).
pub(crate) const FACTOR: f64 = 0.9;

/// The most a fence may fall short of the content's ink height, in em:
/// measured between 0.189 (a 32.99pt fence taken for 36.77pt of ink at
/// 20pt) and 0.332 (a 39.51pt fence refused for 46.15pt).
pub(crate) const SHORTFALL_EM: f64 = 0.25;

/// The markup with every OMML delimiter's fences sized and spaced.
///
/// Markup that does not parse is handed back unchanged, so the layout
/// engine reports the error in its own words.
///
/// # Errors
///
/// The errors of typesetting a delimiter's content.
pub(super) fn prepare(
    mathml: &str,
    options: TypesetOptions,
    face: &MathFace,
) -> Result<String, MathError> {
    let Ok(doc) = Document::parse(mathml) else {
        return Ok(mathml.to_string());
    };
    let root = doc.root_element();
    let display = root.attribute("display").unwrap_or("inline");
    let size = options.font_size_pt;
    let em = |pt: f64| format!("{}em", super::coord(pt / size));

    let mut edits: Vec<(Range<usize>, String)> = Vec::new();
    for row in root.descendants().filter(|n| is_delimiter(*n)) {
        let children: Vec<Node> = row.children().filter(Node::is_element).collect();
        let (Some(open), Some(close)) = (children.first(), children.last()) else {
            continue;
        };
        if children.len() < 2 || !is_fence(*open) || !is_fence(*close) {
            continue;
        }
        // A row whose fences are sized already came back through here: the
        // matrix and the n-ary extraction typeset the parts of markup this
        // has prepared, and a second size on a fence is a repeated
        // attribute the layout engine refuses.
        if is_sized(*open) && is_sized(*close) {
            continue;
        }
        let content = &mathml[open.range().end..close.range().start];
        let set = typeset_mathml_with(
            &format!(
                "<math xmlns=\"http://www.w3.org/1998/Math/MathML\" display=\"{display}\">{content}</math>"
            ),
            options,
            face,
        )?;
        let Some((top, bottom)) = ink(&set.drawables, face) else {
            continue;
        };
        let height = bottom - top;
        let cover = (FACTOR * height).min(height - SHORTFALL_EM * size).max(0.0);
        for fence in [*open, *close] {
            if fence.attribute("stretchy") == Some("true") && !is_sized(fence) {
                let at = fence.range().start + "<mo".len();
                let value = em(cover);
                edits.push((at..at, format!(" minsize=\"{value}\" maxsize=\"{value}\"")));
            }
        }
    }
    if edits.is_empty() {
        return Ok(mathml.to_string());
    }
    edits.sort_by_key(|(range, _)| range.start);
    let mut markup = String::with_capacity(mathml.len() + edits.len() * 48);
    let mut cursor = 0;
    for (range, text) in edits {
        markup.push_str(&mathml[cursor..range.start]);
        markup.push_str(&text);
        cursor = range.end;
    }
    markup.push_str(&mathml[cursor..]);
    Ok(markup)
}

/// Whether `node` is the `<mrow>` of an OMML delimiter.
fn is_delimiter(node: Node) -> bool {
    node.is_element()
        && node.tag_name().name() == "mrow"
        && node
            .attribute("class")
            .is_some_and(|class| class.split_whitespace().any(|t| t == DELIMITER_CLASS))
}

/// Whether `node` is a fence `<mo>` the converter wrote, whose start tag
/// begins with `<mo` so an attribute can be put after it.
fn is_fence(node: Node) -> bool {
    node.is_element() && node.tag_name().name() == "mo" && node.attribute("fence") == Some("true")
}

/// Whether `fence` carries the size [`prepare`] gives a growing fence.
fn is_sized(fence: Node) -> bool {
    fence.attribute("minsize").is_some() || fence.attribute("maxsize").is_some()
}

/// The top and bottom of the ink of `drawables` (y down), in points;
/// `None` when nothing inks.
fn ink(drawables: &[Drawable], face: &MathFace) -> Option<(f64, f64)> {
    let mut extent: Option<(f64, f64)> = None;
    let mut widen = |top: f64, bottom: f64| {
        extent = Some(extent.map_or((top, bottom), |(t, b)| (t.min(top), b.max(bottom))));
    };
    for drawable in drawables {
        match drawable {
            Drawable::Glyph(g) => {
                if let Some((low, high)) = face.ink_extent_em(g.id) {
                    widen(g.y - high * g.size, g.y - low * g.size);
                }
            }
            Drawable::Rule(r) if !r.is_background => widen(r.y, r.y + r.h),
            Drawable::Rule(_) => {}
            Drawable::Line(l) => widen(l.y1.min(l.y2), l.y1.max(l.y2)),
        }
    }
    extent
}

//! Parts of an equation this crate lays out itself, and the boxes that
//! stand in for them in the layout engine's markup.
//!
//! Where PowerPoint sets a construct differently from what the layout
//! engine can be asked for (a matrix's spacing, a display integral's size
//! variant), the construct is taken out of the markup before the engine
//! sees it, laid out here by the measured rule, and replaced by an
//! `<mspace>` of its size whose fill names its slot (see
//! [`super::slots`]). The engine lays out the rest around that box, which
//! stays one layout path: a fence stretches to it, a script attaches to it,
//! a line is spaced by it. The box's position then says where the placed
//! part is drawn.

use std::collections::HashSet;
use std::ops::Range;

use roxmltree::{Document, Node, NodeId};

use super::pieces::Pieces;
use super::slots::{Slot, Slots};
use super::{Drawable, matrix, nary};
use crate::MathError;

/// A part laid out here, at the size of the equation's base level, with its
/// baseline at `y = 0`.
pub(super) struct Placed {
    pub(super) width: f64,
    pub(super) ascent: f64,
    pub(super) descent: f64,
    pub(super) drawables: Vec<Drawable>,
}

impl Placed {
    /// The part's drawables moved onto the box the layout engine placed at
    /// `(x, y)` (its top-left corner) with size `w` by `h`. The box was
    /// sized in em, so a part in a script is drawn at the script's scale.
    pub(super) fn place_at(self, x: f64, y: f64, w: f64, h: f64) -> Vec<Drawable> {
        let natural = self.ascent.max(0.0) + self.descent.max(0.0);
        let scale = if self.width > 0.0 {
            w / self.width
        } else if natural > 0.0 {
            h / natural
        } else {
            1.0
        };
        let baseline = y + self.ascent.max(0.0) * scale;
        self.drawables
            .into_iter()
            .map(|d| transform(d, x, baseline, scale))
            .collect()
    }
}

/// The markup with every outermost part replaced by a box of its size,
/// every `mathbackground` numbered as a slot, the slot table, the parts in
/// index order, and what the parsers of their pieces recovered from.
pub(super) struct Extracted {
    pub(super) markup: String,
    pub(super) slots: Slots,
    pub(super) parts: Vec<Placed>,
    pub(super) warnings: Vec<String>,
}

/// The kinds of part laid out here.
#[derive(Clone, Copy)]
enum Kind {
    Matrix,
    Nary,
}

/// What kind of part `node` is, if it is one.
fn kind(node: Node) -> Option<Kind> {
    if matrix::is_matrix(node) {
        Some(Kind::Matrix)
    } else if nary::is_part(node) {
        Some(Kind::Nary)
    } else {
        None
    }
}

/// Take every outermost part out of `mathml`, lay it out, and number every
/// fill the layout engine will return (see [`super::slots`]).
///
/// Markup that does not parse is handed back unchanged, so the layout
/// engine reports the error in its own words.
///
/// # Errors
///
/// The errors of typesetting a piece of a part, and
/// [`MathError::Unsupported`] for markup holding more fills than a slot can
/// number.
pub(super) fn extract(mathml: &str, pieces: &Pieces) -> Result<Extracted, MathError> {
    let face = pieces.face;
    let mut slots = Slots::default();
    let Ok(doc) = Document::parse(mathml) else {
        return Ok(Extracted {
            markup: mathml.to_string(),
            slots,
            parts: Vec::new(),
            warnings: Vec::new(),
        });
    };
    let too_many = || MathError::Unsupported("the equation holds too many fills".to_string());
    let root = doc.root_element();
    let display = root.attribute("display").unwrap_or("inline");
    // A part inside another is laid out with it: its piece is typeset on
    // its own and passes through here again.
    let found: Vec<(Node, Kind)> = root
        .descendants()
        .filter_map(|n| kind(n).map(|k| (n, k)))
        .filter(|(n, _)| !n.ancestors().skip(1).any(|a| kind(a).is_some()))
        .collect();
    let roots: HashSet<NodeId> = found.iter().map(|(n, _)| n.id()).collect();
    let inside_part = |n: Node| n.ancestors().any(|a| roots.contains(&a.id()));

    // Each edit replaces a byte range of the source; none overlap, since a
    // fill inside a part is numbered when its piece is typeset.
    let mut edits: Vec<(Range<usize>, String)> = Vec::new();
    for node in root
        .descendants()
        .filter(|n| n.is_element() && !inside_part(*n))
    {
        if let Some(attr) = node.attributes().find(|a| a.name() == "mathbackground") {
            let value = slots.document(attr.value(), face).ok_or_else(too_many)?;
            edits.push((attr.range_value(), value));
        }
    }
    let size = pieces.options.font_size_pt;
    let mut parts = Vec::with_capacity(found.len());
    let mut warnings = Vec::new();
    for (index, (node, kind)) in found.iter().enumerate() {
        let (placed, after) = match kind {
            Kind::Matrix => (
                matrix::lay_out(mathml, *node, display, pieces, &mut warnings)?,
                String::new(),
            ),
            Kind::Nary => nary::lay_out(mathml, *node, pieces, &mut warnings)?,
        };
        let slot = slots.push(Slot::Part(index)).ok_or_else(too_many)?;
        let mut box_markup = stand_in(&slot, &placed, size);
        // A fill the document put on the part itself is kept on a row
        // around the box that stands in for it.
        if let Some(fill) = node.attribute("mathbackground") {
            let value = slots.document(fill, face).ok_or_else(too_many)?;
            box_markup = format!("<mrow mathbackground=\"{value}\">{box_markup}</mrow>");
        }
        box_markup.push_str(&after);
        edits.push((node.range(), box_markup));
        parts.push(placed);
    }
    edits.sort_by_key(|(range, _)| range.start);

    let mut markup = String::with_capacity(mathml.len());
    let mut cursor = 0;
    for (range, text) in edits {
        markup.push_str(&mathml[cursor..range.start]);
        markup.push_str(&text);
        cursor = range.end;
    }
    markup.push_str(&mathml[cursor..]);
    Ok(Extracted {
        markup,
        slots,
        parts,
        warnings,
    })
}

/// The box that stands in for a part: its size in em, so it scales with
/// the script level it sits at, and the fill naming its slot. A part whose
/// ink sits wholly above or below the baseline keeps its height on the
/// side it has; a box dimension cannot be negative.
fn stand_in(slot: &str, placed: &Placed, size: f64) -> String {
    let em = |v: f64| format!("{}em", super::fine(v.max(0.0) / size));
    format!(
        "<mspace width=\"{}\" height=\"{}\" depth=\"{}\" mathbackground=\"{slot}\"/>",
        em(placed.width),
        em(placed.ascent),
        em(placed.descent),
    )
}

/// The markup between an element's start and end tags.
pub(super) fn inner_markup<'s>(source: &'s str, node: Node) -> &'s str {
    match (node.first_child(), node.last_child()) {
        (Some(first), Some(last)) => &source[first.range().start..last.range().end],
        _ => "",
    }
}

/// Scale a drawable by `scale` about the origin, then move it by
/// `(dx, dy)`.
pub(super) fn transform(drawable: Drawable, dx: f64, dy: f64, scale: f64) -> Drawable {
    match drawable {
        Drawable::Glyph(mut g) => {
            g.x = dx + g.x * scale;
            g.y = dy + g.y * scale;
            g.size *= scale;
            g.advance *= scale;
            Drawable::Glyph(g)
        }
        Drawable::Rule(mut r) => {
            r.x = dx + r.x * scale;
            r.y = dy + r.y * scale;
            r.w *= scale;
            r.h *= scale;
            Drawable::Rule(r)
        }
        Drawable::Line(mut l) => {
            l.x1 = dx + l.x1 * scale;
            l.y1 = dy + l.y1 * scale;
            l.x2 = dx + l.x2 * scale;
            l.y2 = dy + l.y2 * scale;
            l.thickness *= scale;
            Drawable::Line(l)
        }
    }
}

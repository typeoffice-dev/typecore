//! Text records of the EMF+ SVG player: DrawString and DrawDriverString
//! (MS-EMFPLUS 2.3.4.14 and 2.3.4.8) as SVG `<text>`.
//!
//! The text is written in the font object's family and size and left to
//! the SVG reader to shape, so the glyphs are the reader's, not GDI+'s:
//! the player has no font metrics. DrawString places each line's
//! baseline at an ascent of 0.9 em below the line's top and spaces lines
//! 1.15 em apart (the metrics of a typical sans-serif face), aligns them
//! by the string format, breaks lines only at line feeds (it does not
//! wrap at the layout rectangle's width) and does not add GDI+'s
//! one-sixth-em side padding. DrawDriverString places glyphs at the
//! record's positions; glyph indices that are not Unicode code points
//! cannot be drawn without the font itself and are skipped.

use super::{Object, State, geometry::num};
use crate::{
    converter::svg::node::Node,
    imports::*,
    parser::emf_plus::{
        DriverStringOptionsFlags, EmfPlusDrawDriverString, EmfPlusDrawString,
        FontStyleFlags, StringAlignment, UnitType, objects::EmfPlusFont,
    },
};

/// The ascent of a line, in em, from its top to its baseline.
const ASCENT_EM: f64 = 0.9;
/// The distance between the baselines of two lines, in em.
const LINE_EM: f64 = 1.15;

impl State {
    fn font(&self, id: u8) -> Option<EmfPlusFont> {
        match self.object(id) {
            Some(Object::Font(font)) => Some(font.clone()),
            _ => {
                info!(font_id = %id, "EMF+ font object is not defined");

                None
            }
        }
    }

    /// The font's em size in world units: a size in world units is used
    /// as it is, a size in any other unit is converted to device pixels
    /// and back through the world-to-device scale.
    fn font_size(&self, font: &EmfPlusFont) -> Option<f64> {
        let em = f64::from(font.em_size);
        let size = if font.size_unit == UnitType::UnitTypeWorld {
            em
        } else {
            em * self.unit_scale(font.size_unit) / self.device().length_scale()
        };

        (size.is_finite() && size > 0.0).then_some(size)
    }

    /// A `<text>` element in the font at `size` world units.
    fn text_node(font: &EmfPlusFont, size: f64) -> Node {
        let flags = font.font_style_flags;
        let mut node = Node::new("text")
            .set("font-family", &font.family_name)
            .set("font-size", num(size))
            .set("xml:space", "preserve");
        if flags.contains(FontStyleFlags::BOLD) {
            node = node.set("font-weight", "bold");
        }
        if flags.contains(FontStyleFlags::ITALIC) {
            node = node.set("font-style", "italic");
        }
        let mut decoration = vec![];
        if flags.contains(FontStyleFlags::UNDERLINE) {
            decoration.push("underline");
        }
        if flags.contains(FontStyleFlags::STRIKEOUT) {
            decoration.push("line-through");
        }
        if !decoration.is_empty() {
            node = node.set("text-decoration", decoration.join(" "));
        }

        node
    }

    pub fn draw_string(
        &mut self,
        record: &EmfPlusDrawString,
        defs: &mut Vec<Node>,
    ) -> Vec<Node> {
        if self.dual {
            return vec![];
        }
        let Some(font) = self.font(record.object_id) else {
            return vec![];
        };
        let Some(size) = self.font_size(&font) else {
            info!("EMF+ font size is not a positive number");

            return vec![];
        };
        let Some(brush) = self.brush(&record.brush_id) else {
            return vec![];
        };
        let device = self.device();
        // The text is drawn in world space under the device transform,
        // so its paint is laid out in world space.
        let Some(paint) = brush.paint(&super::Matrix::IDENTITY, defs) else {
            return vec![];
        };
        let (align, line_align) = match super::object_index(record.format_id)
            .and_then(|i| self.objects.get(&i))
        {
            Some(Object::StringFormat(format)) => {
                (format.string_alignment, format.line_align)
            }
            _ => (
                StringAlignment::StringAlignmentNear,
                StringAlignment::StringAlignmentNear,
            ),
        };

        let rect = &record.layout_rect;
        let (x, y) = (f64::from(rect.x), f64::from(rect.y));
        let (w, h) = (f64::from(rect.width), f64::from(rect.height));
        let (anchor, line_x) = match align {
            StringAlignment::StringAlignmentNear => ("start", x),
            StringAlignment::StringAlignmentCenter => ("middle", x + w / 2.0),
            StringAlignment::StringAlignmentFar => ("end", x + w),
        };
        let lines: Vec<&str> = record.string_data.split('\n').collect();
        let block = size * LINE_EM * lines.len() as f64;
        let top = match line_align {
            StringAlignment::StringAlignmentNear => y,
            StringAlignment::StringAlignmentCenter => y + (h - block) / 2.0,
            StringAlignment::StringAlignmentFar => y + h - block,
        };

        let mut group = Node::new("g");
        let mut any = false;
        for (i, line) in lines.iter().enumerate() {
            let line = line.trim_end_matches('\r');
            if line.is_empty() || !self.work.take(font.family_name.len()) {
                continue;
            }
            let baseline = top + size * (ASCENT_EM + LINE_EM * i as f64);
            let node = Self::text_node(&font, size)
                .set("x", num(line_x))
                .set("y", num(baseline))
                .set("text-anchor", anchor)
                .add(Node::new_text(line));
            group = group.add(paint.apply(node, "fill"));
            any = true;
        }
        if !any {
            return vec![];
        }
        let Some(node) = Self::placed(group, &device) else {
            return vec![];
        };

        self.clipped(node, defs)
    }

    pub fn draw_driver_string(
        &mut self,
        record: &EmfPlusDrawDriverString,
        defs: &mut Vec<Node>,
    ) -> Vec<Node> {
        if self.dual {
            return vec![];
        }
        let options = record.driver_string_options_flags;
        if !options.contains(DriverStringOptionsFlags::CMAP_LOOKUP) {
            info!(
                "EMF+ DrawDriverString glyph indices cannot be drawn without the font"
            );

            return vec![];
        }
        let Some(font) = self.font(record.object_id) else {
            return vec![];
        };
        let Some(size) = self.font_size(&font) else {
            info!("EMF+ font size is not a positive number");

            return vec![];
        };
        let Some(brush) = self.brush(&record.brush_id) else {
            return vec![];
        };
        let mut device = self.device();
        if let Some(m) = &record.transform_matrix {
            device = super::Matrix::from(m).then(&device);
        }
        // The glyphs are drawn in their own space under the device
        // transform, so their paint is laid out in that space.
        let Some(paint) = brush.paint(&super::Matrix::IDENTITY, defs) else {
            return vec![];
        };

        // Each glyph is a UTF-16 code unit; a surrogate pair is one
        // character drawn at its first unit's position.
        let mut chars: Vec<(char, usize)> = vec![];
        let mut unit = 0;
        for decoded in char::decode_utf16(record.glyphs.iter().copied()) {
            match decoded {
                Ok(c) => {
                    chars.push((c, unit));
                    unit += c.len_utf16();
                }
                Err(_) => unit += 1,
            }
        }
        let Some(first) = record.glyph_pos.first() else {
            return vec![];
        };
        if chars.is_empty() {
            return vec![];
        }

        let text: String = chars.iter().map(|(c, _)| *c).collect();
        let mut node = Self::text_node(&font, size).add(Node::new_text(&text));
        if options.contains(DriverStringOptionsFlags::REALIZED_ADVANCE) {
            // Only the first glyph is placed; the rest follow by advance.
            node = node
                .set("x", num(f64::from(first.x)))
                .set("y", num(f64::from(first.y)));
        } else {
            let mut xs = vec![];
            let mut ys = vec![];
            for (_, at) in &chars {
                let Some(p) = record.glyph_pos.get(*at) else {
                    break;
                };
                xs.push(num(f64::from(p.x)));
                ys.push(num(f64::from(p.y)));
            }
            node = node.set("x", xs.join(" ")).set("y", ys.join(" "));
        }
        let node = paint.apply(node, "fill");
        let Some(node) = Self::placed(node, &device) else {
            return vec![];
        };

        self.clipped(node, defs)
    }
}

//! The parts of the glyph reader that place a shown string's glyphs:
//! forms followed, fonts read, `TJ` adjustments and the text a glyph reads
//! as.

use super::*;

impl Reader<'_> {
    /// Follow `Do /name` into a form XObject.
    pub(super) fn form(
        &mut self,
        name: &str,
        resources: &Dict,
        state: &State,
        depth: usize,
    ) -> Result<(), GlyphError> {
        let Some(xobjects) = self.document.dict(resources.get("XObject"))? else {
            return Ok(());
        };
        let Some(reference @ Value::Ref(number, _)) = xobjects.get(name) else {
            return Ok(());
        };
        let object = self.document.object(*number)?;
        let Some(dict) = object.value.as_dict() else {
            return Ok(());
        };
        if dict.get("Subtype").and_then(Value::as_name) != Some("Form") {
            return Ok(());
        }
        let matrix = match dict.get("Matrix") {
            Some(value) => {
                <[f64; 6]>::try_from(self.document.numbers(value)?.as_slice()).unwrap_or(IDENTITY)
            }
            None => IDENTITY,
        };
        let inner_resources = self
            .document
            .dict(dict.get("Resources"))?
            .unwrap_or_else(|| self.page_resources.clone());
        let content = self.document.stream_of(reference)?;
        let mut inner = state.clone();
        inner.ctm = multiply(&matrix, &state.ctm);
        self.run(&content, &inner_resources, &mut inner, depth + 1)
    }

    /// The font the state names, read once per page: its resource name
    /// and the key it is kept under in `fonts`. Showing text with no
    /// font, or with one the resources do not hold, is an error.
    pub(super) fn font_key(
        &mut self,
        resources: &Dict,
        state: &State,
    ) -> Result<(String, String), GlyphError> {
        // A string shown with no font, or with one the resources do not
        // hold, is a page whose glyphs cannot be read; dropping them
        // would report a page with fewer glyphs than it draws.
        let Some(name) = state.font.clone() else {
            return Err(GlyphError::Malformed {
                what: "text shown before any Tf".to_string(),
            });
        };
        let fonts = self
            .document
            .dict(resources.get("Font"))?
            .unwrap_or_default();
        let Some(entry) = fonts.get(&name) else {
            return Err(GlyphError::Malformed {
                what: format!("font /{name}, which the resources in force do not hold"),
            });
        };
        let key = match entry {
            Value::Ref(number, _) => format!("#{number}"),
            _ => format!("/{name}"),
        };
        if !self.fonts.contains_key(&key) {
            let Some(dict) = self.document.dict(Some(entry))? else {
                return Err(GlyphError::Malformed {
                    what: format!("font /{name}: not a dictionary"),
                });
            };
            let font = Font::read(self.document, &dict)?;
            self.fonts.insert(key.clone(), font);
        }
        Ok((name, key))
    }

    /// A `TJ` number: the pen moves back by `adjust` thousandths of the
    /// font size (down, for a vertical font).
    pub(super) fn adjust(
        &mut self,
        adjust: f64,
        resources: &Dict,
        state: &State,
        text: &mut Text,
    ) -> Result<(), GlyphError> {
        let (_, key) = self.font_key(resources, state)?;
        let vertical = self.fonts.get(&key).is_some_and(Font::vertical);
        let step = -adjust / 1000.0 * state.font_size;
        if vertical {
            text.advance(0.0, step);
        } else {
            text.advance(step * state.horizontal_scale, 0.0);
        }
        Ok(())
    }

    /// Every glyph of one shown string, placed and then advanced.
    pub(super) fn show(
        &mut self,
        bytes: &[u8],
        resources: &Dict,
        state: &State,
        text: &mut Text,
        spans: &mut [Span],
    ) -> Result<(), GlyphError> {
        let (resource, key) = self.font_key(resources, state)?;
        let Some(font) = self.fonts.get(&key) else {
            return Ok(());
        };
        let size = state.font_size;
        let vertical = font.vertical();
        for code in font.codes(bytes) {
            let device = multiply(&text.matrix, &state.ctm);
            let width = font.width(&code);
            let (origin, advance_vector) = if vertical {
                let (_, vx, vy) = font.vertical_metrics(&code);
                // The text position is the vertical origin; the glyph's
                // own origin sits back from it by the position vector.
                (
                    apply(&device, -vx * size, -vy * size + state.rise),
                    (width * size, 0.0),
                )
            } else {
                (
                    apply(&device, 0.0, state.rise),
                    (width * size * state.horizontal_scale, 0.0),
                )
            };
            let advance_end = apply(&device, advance_vector.0, advance_vector.1);
            let base = apply(&device, 0.0, 0.0);
            let advance_pt = libm::hypot(advance_end.0 - base.0, advance_end.1 - base.1);
            let size_pt = size * libm::hypot(device[2], device[3]);
            let glyph_text = glyph_text(font, &code, spans);
            self.glyphs.push(Glyph {
                code: code.value,
                text: glyph_text,
                font: font.name.clone(),
                resource: resource.clone(),
                size_pt,
                x_pt: origin.0,
                y_pt: origin.1,
                x_px: (origin.0 - self.media_box[0]) * PX_PER_PT,
                y_px: (self.media_box[3] - origin.1) * PX_PER_PT,
                advance_pt,
                object: self.objects,
                invisible: state.render_mode == 3 || state.render_mode == 7,
                vertical,
            });
            let word = if code.length == 1 && code.value == 32 {
                state.word_spacing
            } else {
                0.0
            };
            if vertical {
                let (w1, _, _) = font.vertical_metrics(&code);
                text.advance(0.0, w1 * size + state.char_spacing + word);
            } else {
                text.advance(
                    (width * size + state.char_spacing + word) * state.horizontal_scale,
                    0.0,
                );
            }
        }
        Ok(())
    }
}

/// The text a glyph reads as: the innermost open span's `ActualText`
/// for the first glyph inside it, nothing for the rest of that span,
/// and the font's own map otherwise.
fn glyph_text(font: &Font, code: &Code, spans: &mut [Span]) -> String {
    if let Some(span) = spans.iter_mut().rev().find(|s| s.actual_text.is_some()) {
        if span.taken {
            return String::new();
        }
        span.taken = true;
        return span.actual_text.clone().unwrap_or_default();
    }
    font.text(code)
}

/// A PDF text string: UTF-16BE behind a byte order mark, else
/// PDFDocEncoding read as Latin-1.
pub(super) fn text_string(bytes: &[u8]) -> String {
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        let units: Vec<u16> = rest
            .chunks(2)
            .map(|pair| u16::from_be_bytes([pair[0], pair.get(1).copied().unwrap_or(0)]))
            .collect();
        String::from_utf16_lossy(&units)
    } else {
        bytes.iter().map(|b| char::from(*b)).collect()
    }
}

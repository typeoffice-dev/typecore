//! Wrapped text as the system sets it: the space that ends a wrapped line hangs past the edge,
//! so a line keeps a word whose letters fit although the space after it does not (PowerPoint
//! 16.114's panes, measured: 「대체 텍스트」's question keeps 「및」 2 pt inside the edge; CSS sets
//! text the same way). Hangul breaks between words only, as the text layout does on its own.

use std::sync::Arc;

use egui::text::LayoutJob;
use egui::{Color32, FontId, Galley, Ui};

/// `job` laid out to wrap at `width`, the space that ends each wrapped line hanging past the
/// edge. The galley holds a line break in that space's place, so it is never wider than
/// `width` while its letters fit; a line whose letters alone overrun `width` wraps as the text
/// layout wraps it.
#[must_use]
pub fn wrap_job(ui: &Ui, mut job: LayoutJob, width: f32) -> Arc<Galley> {
    let space = ui.ctx().fonts_mut(|f| {
        job.sections
            .iter()
            .map(|s| f.glyph_width(&s.format.font_id, ' '))
            .fold(0.0_f32, f32::max)
    });
    job.wrap.max_width = width + space;
    let hanging = ui.painter().layout_job(job.clone());
    let fits = hanging.rows.iter().all(|placed| {
        let letters = placed
            .row
            .glyphs
            .iter()
            .filter(|g| !g.chr.is_whitespace())
            .map(|g| g.max_x())
            .fold(0.0_f32, f32::max);
        letters <= width
    });
    if fits && let Some(text) = broken_at_hanging_spaces(&job.text, &hanging) {
        job.text = text;
    }
    job.wrap.max_width = width;
    ui.painter().layout_job(job)
}

/// `text` laid out in `font` and `color` to wrap at `width` ([`wrap_job`]).
#[must_use]
pub fn wrap_text(ui: &Ui, text: String, font: FontId, color: Color32, width: f32) -> Arc<Galley> {
    wrap_job(ui, LayoutJob::simple(text, font, color, width), width)
}

/// `text` with a line break in place of each space that ends a wrapped line of `galley`; none
/// when no wrapped line ends in a space or the galley's letters do not follow the text one by
/// one. A space and a line break are one byte each, so the job's sections keep their ranges.
fn broken_at_hanging_spaces(text: &str, galley: &Galley) -> Option<String> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut at = 0;
    let mut breaks = Vec::new();
    for placed in &galley.rows {
        let glyphs = &placed.row.glyphs;
        for glyph in glyphs {
            let (_, c) = chars.get(at)?;
            if *c != glyph.chr {
                return None;
            }
            at += 1;
        }
        if placed.ends_with_newline {
            at += 1;
        } else if glyphs.last().is_some_and(|g| g.chr == ' ') && at < chars.len() {
            breaks.push(chars[at - 1].0);
        }
    }
    if breaks.is_empty() {
        return None;
    }
    let mut bytes = text.as_bytes().to_vec();
    for b in breaks {
        bytes[b] = b'\n';
    }
    String::from_utf8(bytes).ok()
}

#[cfg(test)]
mod tests {
    use egui::{Context, FontFamily, RawInput};

    use crate::palette::LIGHT;

    use super::*;

    /// The rows of `text` wrapped at `width` in 14-point text, as `wrap` lays them out.
    fn rows(
        text: &str,
        width: impl Fn(&Ui) -> f32,
        wrap: fn(&Ui, String, f32) -> Arc<Galley>,
    ) -> Vec<String> {
        let ctx = Context::default();
        let mut out = Vec::new();
        let mut output = ctx.run_ui(RawInput::default(), |ui| {
            let galley = wrap(ui, text.to_owned(), width(ui));
            out = galley
                .rows
                .iter()
                .map(|r| r.row.glyphs.iter().map(|g| g.chr).collect::<String>())
                .map(|r| r.trim_end().to_owned())
                .collect();
        });
        // The frame's font atlas is not drawn anywhere.
        output.textures_delta.clear();
        out
    }

    fn font() -> FontId {
        FontId::new(14.0, FontFamily::Proportional)
    }

    /// The width of `text` on one line, and of a space.
    fn widths(ui: &Ui, text: &str) -> (f32, f32) {
        let line = ui
            .painter()
            .layout_no_wrap(text.to_owned(), font(), LIGHT.ink)
            .size()
            .x;
        let space = ui.ctx().fonts_mut(|f| f.glyph_width(&font(), ' '));
        (line, space)
    }

    #[test]
    fn a_line_keeps_a_word_whose_letters_fit_and_its_space_hangs() {
        // 「aa bb」 fits with half a space to spare; the space after 「bb」 does not.
        let width = |ui: &Ui| {
            let (line, space) = widths(ui, "aa bb");
            line + space / 2.0
        };
        let ours = rows("aa bb cc", width, |ui, t, w| {
            wrap_text(ui, t, font(), LIGHT.ink, w)
        });
        assert_eq!(ours, ["aa bb", "cc"]);
        // The text layout alone moves 「bb」 down for the space it cannot hold.
        let plain = rows("aa bb cc", width, |ui, t, w| {
            ui.painter().layout(t, font(), LIGHT.ink, w)
        });
        assert_eq!(plain, ["aa", "bb cc"]);
    }

    #[test]
    fn a_word_whose_letters_overrun_still_wraps() {
        // Half a space short of 「aa bb」: 「bb」 goes down as the text layout puts it.
        let width = |ui: &Ui| {
            let (line, space) = widths(ui, "aa bb");
            line - space / 2.0
        };
        let ours = rows("aa bb cc", width, |ui, t, w| {
            wrap_text(ui, t, font(), LIGHT.ink, w)
        });
        assert_eq!(ours, ["aa", "bb cc"]);
    }

    #[test]
    fn the_wrapped_galley_is_never_wider_than_its_width() {
        let ctx = Context::default();
        let mut output = ctx.run_ui(RawInput::default(), |ui| {
            let (line, space) = widths(ui, "aa bb");
            let width = line + space / 2.0;
            let galley = wrap_text(ui, "aa bb cc".to_owned(), font(), LIGHT.ink, width);
            assert!(galley.size().x <= width, "{} > {width}", galley.size().x);
        });
        output.textures_delta.clear();
    }
}

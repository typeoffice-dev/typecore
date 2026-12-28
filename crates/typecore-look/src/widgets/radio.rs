//! An item of a radio list (viewer.md 「치수」 서식 창 · 라디오 행): the dot and the name beside its
//! first line. The list that holds it says how high its rows are and which item is chosen.

use std::sync::Arc;

use egui::text::LayoutJob;
use egui::{
    Color32, CornerRadius, FontFamily, FontId, Galley, Rect, Response, Role, Sense, Ui, Widget,
    WidgetInfo, pos2, vec2,
};
use typecore_l10n::ScreenText;

use crate::palette::colors;
use crate::tokens::radio::*;

/// The item `text` of a radio list, chosen or not. A press on it answers a click; the list
/// changes what is chosen. A name cut past its second line is whole in a tooltip.
#[derive(Debug)]
pub struct Radio<'a> {
    text: &'a ScreenText,
    chosen: bool,
    enabled: bool,
    width: f32,
    height: f32,
}

impl<'a> Radio<'a> {
    /// The item `text`, `width` wide.
    #[must_use]
    pub fn new(text: &'a ScreenText, chosen: bool, width: f32) -> Self {
        Radio {
            text,
            chosen,
            enabled: true,
            width,
            height: HEIGHT,
        }
    }

    /// The least height of its row, the dot in the middle of it.
    #[must_use]
    pub fn row_height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    /// Whether it can be pressed.
    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

impl Widget for Radio<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let Radio {
            text,
            chosen,
            enabled,
            width,
            height,
        } = self;
        let sense = match enabled {
            true => Sense::click(),
            false => Sense::hover(),
        };
        let ink = match enabled {
            true => colors(ui).ink,
            false => colors(ui).ink_3,
        };
        let galley = two_lines(ui, text.as_str(), (width - DOT - GAP).max(1.0), ink);
        let size = vec2(width, galley.size().y.max(height));
        let (rect, response) = ui.allocate_exact_size(size, sense);
        let dot = Rect::from_min_size(
            pos2(rect.left(), rect.top() + height / 2.0 - DOT / 2.0),
            vec2(DOT, DOT),
        );
        radio_dot(ui, dot, chosen);
        let line = galley.rows.first().map_or(galley.size().y, |r| r.height());
        let at = pos2(dot.right() + GAP, dot.center().y - line / 2.0);
        let cut = galley.elided;
        ui.painter().galley(at, galley, ink);
        let label = text.as_str().to_owned();
        response.widget_info(move || {
            WidgetInfo::selected(Role::RadioButton, enabled, chosen, label.clone())
        });
        match cut {
            true => response.on_hover_text(text.as_str()),
            false => response,
        }
    }
}

/// The dot of a radio item in `dot`, [`DOT`] wide and high: the item chosen, or one that is not.
pub fn radio_dot(ui: &Ui, dot: Rect, chosen: bool) {
    let p = colors(ui);
    let fill = if chosen { p.accent } else { p.line_soft };
    let round = CornerRadius::same(u8::MAX);
    ui.painter().rect_filled(dot, round, fill);
    if chosen {
        ui.painter()
            .rect_filled(dot.shrink(INNER_INSET), round, p.panel);
    }
}

/// `text` within `width` on two lines at most, broken between words or, where its words do not
/// fit so, inside them, and cut with an ellipsis past them.
fn two_lines(ui: &Ui, text: &str, width: f32, color: Color32) -> Arc<Galley> {
    let job = |break_anywhere: bool| {
        let font = FontId::new(TEXT, FontFamily::Proportional);
        let mut job = LayoutJob::simple(text.to_owned(), font, color, width);
        job.wrap.max_rows = 2;
        job.wrap.break_anywhere = break_anywhere;
        job
    };
    let galley = ui.painter().layout_job(job(false));
    match galley.elided {
        true => ui.painter().layout_job(job(true)),
        false => galley,
    }
}

//! A row of a dialog's list (the languages of 「언어」, the shows of 「재구성한 쇼」, a show's
//! slides): its name on one line, filled in the accent colour while chosen. A name wider than
//! the list ends in an ellipsis, as PowerPoint 16.114's lists end it; while the pointer is on
//! the row its whole name stands over it in place, past the list's edge, as PowerPoint draws
//! it, and the whole name is what a screen reader reads (viewer.md 「대화상자 치수」 행 간격).

use egui::accesskit::Role;
use egui::{
    Align2, Area, Color32, FontId, Order, Rect, Response, Sense, Ui, Widget, WidgetInfo, pos2, vec2,
};
use typecore_l10n::{SHOWN_LINE, ScreenText, shown};

use super::line_within;
use crate::palette::{colors, colors_of};
use crate::tokens::dialog::{LIST_ROW_INSET, LIST_ROW_TEXT};

/// What a list row names: words the app provides, or words a user wrote (a show's name, a
/// slide's title).
#[derive(Clone, Debug, PartialEq, Eq)]
enum Name {
    Screen(ScreenText),
    Written(String),
}

impl Name {
    fn as_str(&self) -> &str {
        match self {
            Name::Screen(t) => t.as_str(),
            Name::Written(t) => shown(t, SHOWN_LINE),
        }
    }
}

/// One row of a list, `width` wide and `height` high, chosen or not.
#[derive(Clone, Debug)]
pub struct ListOption {
    name: Name,
    on: bool,
    enabled: bool,
    width: f32,
    height: f32,
}

impl ListOption {
    /// The row naming `text`, an app's word, `width` by `height`.
    #[must_use]
    pub fn new(text: ScreenText, width: f32, height: f32) -> Self {
        ListOption {
            name: Name::Screen(text),
            on: false,
            enabled: true,
            width,
            height,
        }
    }

    /// The row naming `text`, words a user wrote, shown as written.
    #[must_use]
    pub fn written(text: impl Into<String>, width: f32, height: f32) -> Self {
        ListOption {
            name: Name::Written(text.into()),
            on: false,
            enabled: true,
            width,
            height,
        }
    }

    /// Draws the row chosen: filled in the accent colour.
    #[must_use]
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    /// Whether the row can be chosen.
    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

/// Paints `text` on one line in a row at `rect` filled with `paint.0` (none: the list's
/// ground), from `left` to the row's end less [`LIST_ROW_INSET`], in `paint.1`; a text wider
/// than that ends in an ellipsis, and while `response` is hovered its whole text stands over the
/// row in place, from the row's corner, in the row's colours, as PowerPoint 16.114 shows a name
/// its list cuts.
pub(crate) fn paint_name(
    ui: &Ui,
    response: &Response,
    rect: Rect,
    left: f32,
    text: &str,
    paint: (Option<Color32>, Color32),
) {
    let (fill, ink) = paint;
    let room = (rect.right() - LIST_ROW_INSET - left).max(0.0);
    let galley = line_within(ui, text, LIST_ROW_TEXT, ink, room);
    let elided = galley.elided;
    if ui.is_rect_visible(rect) {
        if let Some(fill) = fill {
            ui.painter().rect_filled(rect, 0.0, fill);
        }
        let at = Align2::LEFT_CENTER
            .anchor_size(pos2(left, rect.center().y), galley.size())
            .min;
        ui.painter().galley(at, galley, ink);
    }
    // The whole name over the row it is cut in, in the row's colours, as wide as it is.
    if elided && response.hovered() {
        let whole =
            ui.painter()
                .layout_no_wrap(text.to_owned(), FontId::proportional(LIST_ROW_TEXT), ink);
        let size = vec2(
            left - rect.left() + whole.size().x + LIST_ROW_INSET,
            rect.height(),
        );
        let back = fill.unwrap_or(colors_of(ui.ctx()).panel);
        let indent = left - rect.left();
        Area::new(response.id.with("whole name"))
            .order(Order::Tooltip)
            .fixed_pos(rect.min)
            // At the row's corner even where it passes the window's edge.
            .constrain(false)
            .interactable(false)
            .show(ui.ctx(), |ui| {
                let (whole_rect, _) = ui.allocate_exact_size(size, Sense::hover());
                ui.painter().rect_filled(whole_rect, 0.0, back);
                let at = pos2(
                    whole_rect.left() + indent,
                    whole_rect.center().y - whole.size().y / 2.0,
                );
                ui.painter().galley(at, whole, ink);
            });
    }
}

impl Widget for ListOption {
    fn ui(self, ui: &mut Ui) -> Response {
        let sense = match self.enabled {
            true => Sense::click(),
            false => Sense::hover(),
        };
        let (rect, response) = ui.allocate_exact_size(vec2(self.width, self.height), sense);
        let p = colors(ui);
        let hovered = response.hovered();
        let (fill, ink) = match (self.on, self.enabled, hovered) {
            (true, ..) => (Some(p.accent), p.on_accent),
            (false, false, _) => (None, p.ink_3),
            (false, true, true) => (Some(p.hover), p.ink),
            (false, true, false) => (None, p.ink),
        };
        let text = self.name.as_str();
        paint_name(
            ui,
            &response,
            rect,
            rect.left() + LIST_ROW_INSET,
            text,
            (fill, ink),
        );
        let read = text.to_owned();
        let (on, enabled) = (self.on, self.enabled);
        response.widget_info(move || WidgetInfo::selected(Role::ListBoxOption, enabled, on, &read));
        response
    }
}

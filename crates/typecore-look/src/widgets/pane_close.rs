//! A pane header's close button (mockup `.pane-h .x`): a filled circle with the dismiss mark in
//! the pane's colour, darker under the pointer.

use egui::{CornerRadius, Response, Role, Sense, Ui, Widget, pos2, vec2};
use typecore_l10n::ScreenText;

use super::name;
use crate::Look;
use crate::icons::{Icon, IconSize};
use crate::palette::colors;

/// The close button of a pane's header, named `text` for screen readers.
#[derive(Debug)]
pub struct PaneClose<'a> {
    look: &'a Look,
    text: ScreenText,
}

impl<'a> PaneClose<'a> {
    /// The button's side, in points (mockup `.pane-h .x`: 18).
    pub const SIDE: f32 = 18.0;

    /// The close button named `text`.
    #[must_use]
    pub fn new(look: &'a Look, text: ScreenText) -> Self {
        PaneClose { look, text }
    }
}

impl Widget for PaneClose<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let p = colors(ui);
        let (rect, response) = ui.allocate_exact_size(vec2(Self::SIDE, Self::SIDE), Sense::click());
        if ui.is_rect_visible(rect) {
            let fill = if response.hovered() { p.ink } else { p.ink_2 };
            ui.painter()
                .rect_filled(rect, CornerRadius::same(u8::MAX), fill);
            let side = f32::from(IconSize::S12.points());
            self.look.paint_icon(
                ui,
                Icon::Dismiss,
                IconSize::S12,
                pos2(rect.center().x - side / 2.0, rect.center().y - side / 2.0),
                p.panel,
                true,
            );
        }
        name(&response, Role::Button, true, &self.text);
        response
    }
}

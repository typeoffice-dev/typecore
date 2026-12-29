//! The primary and secondary buttons of dialogs, message bars and information pages.

use std::sync::Arc;

use egui::{
    Color32, CornerRadius, FontId, Galley, Response, Role, Sense, Stroke, StrokeKind, Ui, Vec2,
    Widget, WidgetInfo, pos2, vec2,
};
use typecore_l10n::ScreenText;

use super::{line_cut, name};
use crate::Look;
use crate::form::Metrics;
use crate::icons::{Icon, IconSize};
use crate::palette::colors;
use crate::tokens::button::{
    ALERT, BAR, ButtonMetrics, DIALOG, DIALOG_MIN_WIDTH, FIELD, LARGE, RADIUS, REGULAR, ROW, TOUCH,
    TOUCH_RADIUS,
};
use crate::tokens::text::LINE_HEIGHT;
use crate::tokens::{DISABLED_OPACITY, LINE_WIDTH, field};

/// The size of the arrow of a button that opens a menu.
const ARROW: IconSize = IconSize::S12;

/// A primary button (the accent colour with white text), a secondary one (white with a border)
/// (viewer.md 「위젯」 주 단추 · 보조 단추) or one that stops what runs (the error red with white
/// text), with an optional icon before its text and, when it opens a menu, an arrow after it. A
/// disabled secondary button draws its text faint and its icon at 35 %; the others, disabled,
/// draw all of themselves at 35 %. A secondary button also draws the box of a value picked in
/// another window among a dialog's fields ([`Button::as_field`]).
#[derive(Debug)]
pub struct Button<'a> {
    look: &'a Look,
    text: ScreenText,
    kind: Kind,
    icon: Option<Icon>,
    opens_menu: bool,
    large: bool,
    place: Place,
    enabled: bool,
    widest: f32,
    /// What the value of a field is ([`Button::as_field`]).
    label: Option<ScreenText>,
}

/// What a button is for, which sets its colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Primary,
    Secondary,
    Stop,
}

/// Where a button stands, which sets its size at the pointer sizes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    /// A page or a dialog's body.
    Page,
    /// A message bar.
    Bar,
    /// Under the text of a list's row.
    Row,
    /// A dialog's button row.
    Dialog,
    /// An alert's button row.
    Alert,
    /// Among a dialog's fields, as one of them.
    Field,
}

impl<'a> Button<'a> {
    /// The primary button `text`.
    #[must_use]
    pub fn primary(look: &'a Look, text: ScreenText) -> Self {
        Button {
            look,
            text,
            kind: Kind::Primary,
            icon: None,
            opens_menu: false,
            large: false,
            place: Place::Page,
            enabled: true,
            widest: f32::INFINITY,
            label: None,
        }
    }

    /// The secondary button `text`.
    #[must_use]
    pub fn secondary(look: &'a Look, text: ScreenText) -> Self {
        Button {
            kind: Kind::Secondary,
            ..Button::primary(look, text)
        }
    }

    /// The button `text` that stops what runs.
    #[must_use]
    pub fn stop(look: &'a Look, text: ScreenText) -> Self {
        Button {
            kind: Kind::Stop,
            ..Button::primary(look, text)
        }
    }

    /// Draws `icon` before the text.
    #[must_use]
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Draws the arrow of a button that opens a menu after the text.
    #[must_use]
    pub fn opens_menu(mut self) -> Self {
        self.opens_menu = true;
        self
    }

    /// The start page's size.
    #[must_use]
    pub fn large(mut self) -> Self {
        self.large = true;
        self
    }

    /// A message bar's size: 20 points high at the pointer sizes.
    #[must_use]
    pub fn in_bar(mut self) -> Self {
        self.place = Place::Bar;
        self
    }

    /// The size under the text of a list's row: its text 11.5 points, 20 points high at the
    /// pointer sizes.
    #[must_use]
    pub fn in_row(mut self) -> Self {
        self.place = Place::Row;
        self
    }

    /// A dialog's button row's size: 24 points high and at least
    /// [`DIALOG_MIN_WIDTH`] wide at the pointer sizes.
    #[must_use]
    pub fn in_dialog(mut self) -> Self {
        self.place = Place::Dialog;
        self
    }

    /// An alert's button row's size: 28 points high, its text 13, at the pointer sizes; as
    /// wide as the column it stands in when that is laid out justified.
    #[must_use]
    pub fn in_alert(mut self) -> Self {
        self.place = Place::Alert;
        self
    }

    /// Draws the button as a field of a dialog, `width` points wide: a value that is picked in
    /// another window, as a folder is in the system's. The icon and the value stand at the
    /// field's start and the arrow at its end; a value the field has no room for ends in an
    /// ellipsis, and the whole of it stands under the pointer. Screen readers read `label` before
    /// the value.
    #[must_use]
    pub fn as_field(mut self, label: ScreenText, width: f32) -> Self {
        self.place = Place::Field;
        self.opens_menu = true;
        self.label = Some(label);
        self.at_most(width)
    }

    /// Whether the button can be pressed.
    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Makes the button no wider than `width`: a text that needs more (one that holds a title a
    /// document writes) ends in an ellipsis, and the whole of it stands under the pointer.
    #[must_use]
    pub fn at_most(mut self, width: f32) -> Self {
        self.widest = width;
        self
    }
}

impl Button<'_> {
    fn metrics(&self, ui: &Ui) -> ButtonMetrics {
        match (self.large, Metrics::of(ui).touch(), self.place) {
            (_, _, Place::Field) => FIELD,
            (true, ..) => LARGE,
            (false, true, _) => TOUCH,
            (false, false, Place::Bar) => BAR,
            (false, false, Place::Row) => ROW,
            (false, false, Place::Dialog) => DIALOG,
            (false, false, Place::Alert) => ALERT,
            (false, false, Place::Page) => REGULAR,
        }
    }

    /// The size the button takes in `ui`.
    #[must_use]
    pub fn size(&self, ui: &Ui) -> Vec2 {
        let m = self.metrics(ui);
        let galley = self.text_line(ui, &m, colors(ui).ink);
        self.size_of(ui, &m, galley.size().x)
    }

    /// The icon with the room after it; nothing for a button of text alone.
    fn icon_width(&self, m: &ButtonMetrics) -> f32 {
        self.icon
            .map_or(0.0, |_| f32::from(m.icon.points()) + m.gap)
    }

    /// What the arrow of a button that opens a menu takes after the text.
    fn arrow_width(&self, m: &ButtonMetrics) -> f32 {
        match self.opens_menu {
            true => f32::from(ARROW.points()) + m.gap,
            false => 0.0,
        }
    }

    /// The text on one line, cut where the button would be wider than it may be.
    fn text_line(&self, ui: &Ui, m: &ButtonMetrics, color: Color32) -> Arc<Galley> {
        let around = (m.padding.0 + LINE_WIDTH) * 2.0 + self.icon_width(m) + self.arrow_width(m);
        let font = FontId::proportional(m.text);
        let room = (self.widest - around).max(0.0);
        line_cut(ui, self.text.as_str(), font, color, room)
    }

    fn size_of(&self, ui: &Ui, m: &ButtonMetrics, text_width: f32) -> Vec2 {
        let icon = self.icon_width(m) + self.arrow_width(m);
        // The content is a line of text at the windows' line height, or the icon where it is
        // the taller (mockup `.pbtn`: an inline flex box whose items stand in the middle).
        let content_height = self
            .icon
            .map_or(0.0, |_| f32::from(m.icon.points()))
            .max(m.text * LINE_HEIGHT);
        // The border stands outside the padding, as the mockup's `.pbtn` (a content box with a
        // 1px border) draws it.
        let target = Metrics::of(ui).min_target;
        let least_width = match self.place == Place::Dialog && !Metrics::of(ui).touch() {
            true => DIALOG_MIN_WIDTH,
            false => 0.0,
        };
        // In a column laid out justified (the stacked buttons of a narrow dialog or page) a
        // button is as wide as the column; a field is as wide as it was asked for.
        let justified = ui.layout().horizontal_justify() && ui.layout().is_vertical();
        let across = match (self.place, justified) {
            (Place::Field, _) => self.widest,
            (_, true) => ui.available_width(),
            (_, false) => 0.0,
        };
        vec2(
            ((m.padding.0 + LINE_WIDTH) * 2.0 + icon + text_width)
                .max(target)
                .max(least_width)
                .max(across),
            ((m.padding.1 + LINE_WIDTH) * 2.0 + content_height).max(target),
        )
    }
}

impl Widget for Button<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let m = self.metrics(ui);
        let dim = |c: Color32| {
            if self.enabled {
                c
            } else {
                c.gamma_multiply(DISABLED_OPACITY)
            }
        };
        let p = colors(ui);
        let filled = |ground: Color32| (dim(ground), dim(ground), dim(p.on_accent));
        let (fill, stroke, ink) = match (self.kind, self.enabled) {
            (Kind::Primary, _) => filled(p.accent),
            (Kind::Stop, _) => filled(p.error),
            (Kind::Secondary, true) => (p.panel, p.field_border, p.ink),
            (Kind::Secondary, false) => (p.panel, p.field_border, p.ink_3),
        };
        let secondary = self.kind == Kind::Secondary;
        let galley = self.text_line(ui, &m, ink);
        let cut = galley.elided;
        let icon_side = self.icon_width(&m);
        let size = self.size_of(ui, &m, galley.size().x);
        let sense = if self.enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(size, sense);
        if ui.is_rect_visible(rect) {
            let fill = match (secondary, self.enabled) {
                (true, true) if response.is_pointer_button_down_on() => p.pressed,
                (true, true) if response.hovered() => p.hover,
                _ => fill,
            };
            let as_field = self.place == Place::Field;
            let radius = CornerRadius::same(match (as_field, Metrics::of(ui).touch()) {
                (true, _) => field::RADIUS,
                (false, true) => TOUCH_RADIUS,
                (false, false) => RADIUS,
            });
            ui.painter().rect(
                rect,
                radius,
                fill,
                Stroke::new(LINE_WIDTH, stroke),
                StrokeKind::Inside,
            );
            // The content stands in the middle of a button the touch target widened, and at the
            // start of a field.
            let content = icon_side + galley.size().x + self.arrow_width(&m);
            let end = m.padding.0 + LINE_WIDTH;
            let mut x = match as_field {
                true => rect.left() + end,
                false => rect.center().x - content / 2.0,
            };
            if let Some(icon) = self.icon {
                let side = f32::from(m.icon.points());
                let at = pos2(x, rect.center().y - side / 2.0);
                // A disabled filled button's colour is already at 35 %.
                let icon_enabled = self.enabled || !secondary;
                let icon_color = match (as_field, secondary) {
                    (true, _) => p.ink_2,
                    (false, true) => p.ink,
                    (false, false) => ink,
                };
                self.look
                    .paint_icon(ui, icon, m.icon, at, icon_color, icon_enabled);
                x += icon_side;
            }
            let at = pos2(x, rect.center().y - galley.size().y / 2.0);
            let text_end = x + galley.size().x;
            ui.painter().galley(at, galley, ink);
            if self.opens_menu {
                let side = f32::from(ARROW.points());
                let x = match as_field {
                    true => rect.right() - end - side,
                    false => text_end + m.gap,
                };
                let at = pos2(x, rect.center().y - side / 2.0);
                self.look
                    .paint_icon(ui, Icon::ChevronDown, ARROW, at, ink, true);
            }
        }
        match &self.label {
            Some(label) => {
                let enabled = self.enabled;
                let read = format!("{}: {}", label.as_str(), self.text.as_str());
                response
                    .widget_info(move || WidgetInfo::labeled(Role::Button, enabled, read.clone()));
            }
            None => name(&response, Role::Button, self.enabled, &self.text),
        }
        match cut {
            true => response.on_hover_text(self.text.as_str()),
            false => response,
        }
    }
}

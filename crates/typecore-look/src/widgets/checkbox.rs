//! The checkbox of settings rows and dialogs (viewer.md 「위젯」 확인란), and its mixed state
//! for a value several things hold differently.

use egui::accesskit::Toggled;
use egui::{
    Color32, CornerRadius, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, Widget, WidgetInfo,
    pos2, vec2,
};
use typecore_l10n::ScreenText;

use super::{describe, line_within, wrapped};
use crate::Look;
use crate::form::Metrics;
use crate::icons::{Icon, IconSize};
use crate::palette::colors;
use crate::tokens::checkbox::*;
use crate::tokens::{DISABLED_OPACITY, LINE_WIDTH, PROSE_WIDTH, settings, text, touch};

/// A checkbox toggling `checked`, labelled `text`, with an optional description under the
/// label, wrapped at [`PROSE_WIDTH`] and given to screen readers as the checkbox's
/// description. Checked, the box takes the accent colour with a white `checkmark`. Mixed (the
/// things it is about hold the value differently), the box takes the accent colour with a white
/// bar, screen readers hear it as mixed, and a press checks it, or unchecks it where the form it
/// stands in says so ([`Checkbox::clears_mixed`]). On a touch screen the box is larger and what
/// takes the press is at least as high as a target (viewer.md 「터치 치수」 터치 확인란).
#[derive(Debug)]
pub struct Checkbox<'a> {
    look: &'a Look,
    checked: &'a mut bool,
    text: ScreenText,
    description: Option<ScreenText>,
    enabled: bool,
    mixed: bool,
    box_only: bool,
    clears: bool,
    /// Whether it is a setting's row on a touch screen.
    touch_row: bool,
    /// The size of its label.
    text_size: f32,
}

/// The sizes a checkbox is drawn at.
struct Sizes {
    /// The box's side and corners, and its mark's size.
    side: f32,
    radius: u8,
    mark: IconSize,
    /// The space before the box, and between it and the words.
    before: f32,
    gap: f32,
    /// The least height of what takes the press.
    height: f32,
}

impl Sizes {
    /// The sizes of the form `ui`'s context was handed; `touch_row` of a setting's row on a
    /// touch screen.
    fn of(ui: &Ui, touch_row: bool) -> Self {
        let metrics = Metrics::of(ui);
        if !metrics.touch {
            return Sizes {
                side: BOX,
                radius: RADIUS,
                mark: IconSize::S12,
                before: 0.0,
                gap: GAP,
                height: HEIGHT,
            };
        }
        let beside = (metrics.min_target - touch::CHECK) / 2.0;
        let (before, gap) = match touch_row {
            true => (beside, beside + settings::COLUMN_GAP),
            false => (0.0, touch::CHECK_GAP),
        };
        Sizes {
            side: touch::CHECK,
            radius: touch::CHECK_RADIUS,
            mark: IconSize::S16,
            before,
            gap,
            height: metrics.min_target,
        }
    }

    /// Where the words begin, from the checkbox's left.
    fn words_at(&self) -> f32 {
        self.before + self.side + self.gap
    }
}

impl<'a> Checkbox<'a> {
    /// The checkbox `text` toggling `checked`.
    #[must_use]
    pub fn new(look: &'a Look, checked: &'a mut bool, text: ScreenText) -> Self {
        Checkbox {
            look,
            checked,
            text,
            description: None,
            enabled: true,
            mixed: false,
            box_only: false,
            clears: false,
            touch_row: false,
            text_size: text::SMALL,
        }
    }

    /// Draws it as a setting's row on a touch screen: the box in the middle of a column as wide
    /// as a target, the words the row's column gap after that column, and the press taken by the
    /// whole row, the space above and below the words with it.
    #[must_use]
    pub(super) fn touch_row(mut self) -> Self {
        self.touch_row = true;
        self
    }

    /// How wide a checkbox is drawn whose label is `label` wide, in the form `ui`'s context was
    /// handed: the room a row that measures its parts keeps for it.
    #[must_use]
    pub fn width(ui: &Ui, label: f32) -> f32 {
        Sizes::of(ui, false).words_at() + label
    }

    /// Draws the label `size` points high, as the place the checkbox stands in sets it.
    #[must_use]
    pub fn text_size(mut self, size: f32) -> Self {
        self.text_size = size;
        self
    }

    /// Draws the box alone, its label only read by screen readers: a box in a table's column,
    /// whose row says what it is about.
    #[must_use]
    pub fn box_only(mut self) -> Self {
        self.box_only = true;
        self
    }

    /// Shows the mixed state in place of `checked`: a press then checks it.
    #[must_use]
    pub fn mixed(mut self, mixed: bool) -> Self {
        self.mixed = mixed;
        self
    }

    /// A press on the mixed state unchecks it: the rows of a pane about several elements
    /// (measured in PowerPoint 16.114's format pane).
    #[must_use]
    pub fn clears_mixed(mut self) -> Self {
        self.clears = true;
        self
    }

    /// Shows `description` under the label, as a settings row does.
    #[must_use]
    pub fn description(mut self, description: ScreenText) -> Self {
        self.description = Some(description);
        self
    }

    /// Whether it can be toggled.
    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

impl Widget for Checkbox<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let ink = if self.enabled {
            colors(ui).ink
        } else {
            colors(ui).ink_3
        };
        let sizes = Sizes::of(ui, self.touch_row);
        let words_at = sizes.words_at();
        let wrap_at = (ui.available_width() - words_at).clamp(0.0, PROSE_WIDTH);
        // A name longer than the room wraps under itself, the box beside its first line.
        let label = match self.box_only {
            true => line_within(ui, "", self.text_size, ink, wrap_at),
            false => wrapped(ui, &self.text, self.text_size, ink, wrap_at),
        };
        let description = self.description.as_ref().map(|d| {
            wrapped(
                ui,
                d,
                text::SMALL,
                if self.enabled {
                    colors(ui).ink_2
                } else {
                    colors(ui).ink_3
                },
                wrap_at,
            )
        });
        let text_width = description
            .as_ref()
            .map_or(label.size().x, |d| label.size().x.max(d.size().x));
        let text_height = label.size().y
            + description
                .as_ref()
                .map_or(0.0, |d| DESCRIPTION_GAP + d.size().y);
        // The space over the words: a row's own, or what a box higher than their first line needs.
        let first_height = label.rows.first().map_or(0.0, |row| row.height());
        let (width, above) = match (self.touch_row, self.box_only) {
            (true, _) => (ui.available_width(), settings::PADDING),
            (false, true) => (sizes.side, 0.0),
            (false, false) => (
                words_at + text_width,
                ((sizes.side - first_height) / 2.0).max(0.0),
            ),
        };
        let size = vec2(width, sizes.height.max(text_height + above * 2.0));
        let sense = if self.enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, mut response) = ui.allocate_exact_size(size, sense);
        if response.clicked() {
            *self.checked = match self.mixed {
                true => !self.clears,
                false => !*self.checked,
            };
            response.mark_changed();
        }
        // The state drawn is the one before the press, as the frame shows it.
        let mixed = self.mixed && !response.changed();
        if ui.is_rect_visible(rect) {
            // The words stand in the middle of what takes the press, and the box beside their
            // first line, or in the middle of a row.
            let words_top = rect.center().y - text_height / 2.0;
            let first_line = match (description.is_some(), label.rows.as_slice()) {
                _ if self.touch_row => rect.center().y,
                (false, [_]) | (_, []) => rect.center().y,
                (_, [first, ..]) => words_top + first.height() / 2.0,
            };
            let box_rect = Rect::from_center_size(
                pos2(rect.left() + sizes.before + sizes.side / 2.0, first_line),
                vec2(sizes.side, sizes.side),
            );
            let dim = |c: Color32| {
                if self.enabled {
                    c
                } else {
                    c.gamma_multiply(DISABLED_OPACITY)
                }
            };
            let radius = CornerRadius::same(sizes.radius);
            if mixed {
                ui.painter()
                    .rect_filled(box_rect, radius, dim(colors(ui).accent));
                let bar =
                    Rect::from_center_size(box_rect.center(), vec2(MIXED_BAR, LINE_WIDTH * 2.0));
                ui.painter()
                    .rect_filled(bar, CornerRadius::same(1), colors(ui).on_accent);
            } else if *self.checked {
                ui.painter()
                    .rect_filled(box_rect, radius, dim(colors(ui).accent));
                let side = f32::from(sizes.mark.points());
                self.look.paint_icon(
                    ui,
                    Icon::Checkmark,
                    sizes.mark,
                    box_rect.center() - vec2(side, side) / 2.0,
                    colors(ui).on_accent,
                    self.enabled,
                );
            } else {
                ui.painter().rect(
                    box_rect,
                    radius,
                    colors(ui).panel,
                    Stroke::new(LINE_WIDTH, dim(colors(ui).check_border)),
                    StrokeKind::Inside,
                );
            }
            let x = rect.left() + words_at;
            let label_top = words_top;
            let label_height = label.size().y;
            ui.painter().galley(pos2(x, label_top), label, ink);
            if let Some(d) = description {
                ui.painter().galley(
                    pos2(x, label_top + label_height + DESCRIPTION_GAP),
                    d,
                    colors(ui).ink_2,
                );
            }
        }
        let (checked, enabled, name) = (*self.checked, self.enabled, self.text.as_str().to_owned());
        response.widget_info(move || {
            WidgetInfo::selected(Role::CheckBox, enabled, checked, name.clone())
        });
        if mixed {
            response.ctx.accesskit_node_builder(response.id, |node| {
                node.set_toggled(Toggled::Mixed);
            });
        }
        if let Some(d) = &self.description {
            describe(&response, d);
        }
        response
    }
}

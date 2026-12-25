//! The dropdown: a box showing the chosen value, with a list of the values under it while open.
//! A screen reader presses it, opens and closes its list (AccessKit Click, Expand, Collapse)
//! and picks from the list as a pointer does.

use egui::accesskit::Action;
use egui::{
    CornerRadius, FontFamily, FontId, Popup, PopupCloseBehavior, Response, Role, ScrollArea, Sense,
    Stroke, StrokeKind, Ui, WidgetInfo, pos2, vec2,
};
use typecore_l10n::ScreenText;

use super::menu::{MenuItem, MenuKind, menu_frame, menu_heading, menu_separator, separator_height};
use super::{line, line_within};
use crate::Look;
use crate::form::Metrics;
use crate::icons::{Icon, IconSize};
use crate::palette::{colors, colors_of};
use crate::tokens::dropdown::*;
use crate::tokens::field::RING;
use crate::tokens::{LINE_WIDTH, text};

/// An option of a [`Dropdown`]'s list that turns something on or off in place of being one of the
/// values to choose from (「다음 소리까지 반복」 under a list of sounds).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToggleOption {
    /// Its index among the options.
    pub at: usize,
    /// Whether what it turns on is on: a check mark stands before its name, in its usual weight.
    pub on: bool,
    /// Whether it can be pressed now.
    pub enabled: bool,
}

/// A dropdown of `options`, each a value of `T` with its name; `chosen` is the index of the
/// one shown. The box is [`HEIGHT`] high and `width` wide; pressed, it opens the list of names
/// under it (the light menu, the chosen name in bold with a check mark), and the name pressed
/// is answered. A list longer than the window has room for beside the box scrolls, and opens on
/// the chosen name. Screen readers read the box as a button named `name` whose value is the name
/// shown.
#[derive(Debug)]
pub struct Dropdown<'a, T> {
    look: &'a Look,
    name: ScreenText,
    options: Vec<(T, ScreenText)>,
    chosen: usize,
    width: f32,
    enabled: bool,
    /// What the box shows in place of the chosen name (the variant bar's 「크기: 기본」).
    shown: Option<ScreenText>,
    /// Whether no option is chosen: the box shows `shown`, screen readers hear it, and the
    /// list marks no name.
    none: bool,
    height: f32,
    radius: u8,
    /// Whether a shown name wider than the box is cut in place of widening it.
    cut: bool,
    /// The size of the shown name (the format pane's lists, mockup `.inp`).
    text_size: f32,
    /// The names of groups of options, each standing over the option at its index.
    headings: Vec<(usize, ScreenText)>,
    /// The options a line stands over, by their index.
    lines: Vec<usize>,
    toggles: Vec<ToggleOption>,
}

impl<'a, T: Clone> Dropdown<'a, T> {
    /// The dropdown named `name` (for screen readers) over `options`, showing the one at
    /// `chosen`, `width` points wide.
    #[must_use]
    pub fn new(
        look: &'a Look,
        name: ScreenText,
        options: Vec<(T, ScreenText)>,
        chosen: usize,
        width: f32,
    ) -> Self {
        Dropdown {
            look,
            name,
            options,
            chosen,
            width,
            enabled: true,
            shown: None,
            none: false,
            height: HEIGHT,
            radius: RADIUS,
            cut: false,
            text_size: text::BODY,
            headings: Vec::new(),
            lines: Vec::new(),
            toggles: Vec::new(),
        }
    }

    /// Shows `text` in the box in place of the chosen name; the list still names each value.
    #[must_use]
    pub fn shown(mut self, text: ScreenText) -> Self {
        self.shown = Some(text);
        self
    }

    /// Chooses none of the options and shows `text` (values that differ, a value the options
    /// do not hold); screen readers hear `text` and the list marks no name.
    #[must_use]
    pub fn unchosen(mut self, text: ScreenText) -> Self {
        self.shown = Some(text);
        self.none = true;
        self
    }

    /// Draws the shown name `size` points high, as the place the box stands in sets it.
    #[must_use]
    pub fn text_size(mut self, size: f32) -> Self {
        self.text_size = size;
        self
    }

    /// Draws the box `height` points high with corners of `radius` (the variant bar's smaller
    /// box) in place of [`HEIGHT`] and [`RADIUS`].
    #[must_use]
    pub fn size(mut self, height: f32, radius: u8) -> Self {
        self.height = height;
        self.radius = radius;
        self
    }

    /// Keeps the box at its width whatever it shows, for the names a person wrote (a file's, a
    /// column's): one that is wider is cut with an ellipsis and told whole over the box while the
    /// pointer is on it. Screen readers read it whole.
    #[must_use]
    pub fn cut(mut self) -> Self {
        self.cut = true;
        self
    }

    /// Names groups of the options in the list: each heading stands over the option at its
    /// index, is not chosen nor reached by the keyboard, and screen readers read it as a
    /// heading.
    #[must_use]
    pub fn headings(mut self, headings: Vec<(usize, ScreenText)>) -> Self {
        self.headings = headings;
        self
    }

    /// Draws the line between two groups of the options over each option whose index is in
    /// `lines`.
    #[must_use]
    pub fn lines(mut self, lines: Vec<usize>) -> Self {
        self.lines = lines;
        self
    }

    /// Makes the options `toggles` names turn something on or off: the value of one pressed is
    /// answered as any other's is, and screen readers read it as a check box.
    #[must_use]
    pub fn toggles(mut self, toggles: Vec<ToggleOption>) -> Self {
        self.toggles = toggles;
        self
    }

    /// Whether a value can be chosen.
    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Draws the box in `ui`; the value of the name pressed in the list, if one was.
    pub fn show(self, ui: &mut Ui) -> Option<T> {
        self.show_in_popup(ui).0
    }

    /// Draws the box in `ui`, the content of a popup: the value of the name pressed in the list,
    /// and whether the list stands open after this frame. The list is then the one popup egui
    /// holds open, and the popup the box stands in has to hold itself open under it.
    pub fn show_in_popup(self, ui: &mut Ui) -> (Option<T>, bool) {
        let shown = self
            .shown
            .clone()
            .or_else(|| self.options.get(self.chosen).map(|(_, name)| name.clone()));
        let sense = if self.enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let ink = if self.enabled {
            colors(ui).ink
        } else {
            colors(ui).ink_3
        };
        // The box is as wide as it was asked for, or as wide as its value needs: a widget does
        // not cut the app's text, only a person's where the box is told to.
        let arrow = f32::from(IconSize::S12.points());
        let within = (self.width - PADDING * 2.0 - GAP - arrow).max(0.0);
        let galley = shown.as_ref().map(|name| match self.cut {
            true => line_within(ui, name.as_str(), self.text_size, ink, within),
            false => line(ui, name, self.text_size, FontFamily::Proportional, ink),
        });
        let elided = galley.as_ref().is_some_and(|g| g.elided);
        let needed = galley.as_ref().map_or(0.0, |g| g.size().x) + PADDING * 2.0 + GAP + arrow;
        let width = self.width.max(needed);
        let height = self.height.max(Metrics::of(ui).min_target);
        let (rect, response) = ui.allocate_exact_size(vec2(width, height), sense);
        let list = Popup::default_response_id(&response);
        // A screen reader opens and closes the list by AccessKit's Expand and Collapse; its
        // Click is the press egui answers as a pointer's.
        let (expand, collapse) = ui.input(|i| {
            (
                i.has_accesskit_action_request(response.id, Action::Expand),
                i.has_accesskit_action_request(response.id, Action::Collapse),
            )
        });
        if self.enabled && expand {
            Popup::open_id(ui.ctx(), list);
        } else if collapse {
            Popup::close_id(ui.ctx(), list);
        }
        let open = Popup::is_id_open(ui.ctx(), list);
        if ui.is_rect_visible(rect) {
            let radius = CornerRadius::same(self.radius);
            ui.painter().rect_filled(rect, radius, colors(ui).panel);
            let border = if open {
                colors(ui).accent
            } else {
                colors(ui).field_border
            };
            ui.painter().rect_stroke(
                rect,
                radius,
                Stroke::new(LINE_WIDTH, border),
                StrokeKind::Inside,
            );
            if open {
                ui.painter().rect_stroke(
                    rect.expand(RING / 2.0),
                    CornerRadius::same(self.radius + 1),
                    Stroke::new(RING, colors(ui).accent_soft),
                    StrokeKind::Middle,
                );
            }
            let arrow_at = pos2(
                rect.right() - PADDING - arrow,
                rect.center().y - arrow / 2.0,
            );
            self.look.paint_icon(
                ui,
                Icon::ChevronDown,
                IconSize::S12,
                arrow_at,
                ink,
                self.enabled,
            );
            if let Some(galley) = galley {
                ui.painter().galley(
                    pos2(
                        rect.left() + PADDING,
                        rect.center().y - galley.size().y / 2.0,
                    ),
                    galley,
                    ink,
                );
            }
        }
        // A screen reader hears the name and the chosen name, whatever the box shows; with none
        // chosen, what the box shows.
        let value = match (self.none, &self.shown) {
            (true, Some(text)) => text.as_str(),
            _ => self
                .options
                .get(self.chosen)
                .map_or("", |(_, name)| name.as_str()),
        };
        let label = format!("{}: {value}", self.name.as_str());
        let enabled = self.enabled;
        response.widget_info(move || WidgetInfo::labeled(Role::ComboBox, enabled, label.clone()));
        let response = match &shown {
            Some(name) if elided && !open => response.on_hover_text(name.as_str()),
            _ => response,
        };
        let chosen = (!self.none).then_some(self.chosen);
        let picked = ValueList::new(self.look, &self.options, chosen, width)
            .divided(&self.headings, &self.lines)
            .toggles(&self.toggles)
            .show(&response);
        // Whether the list is open as this frame leaves it: a press this frame opened or
        // closed it.
        let open = Popup::is_id_open(ui.ctx(), list);
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_expanded(open);
            if enabled {
                node.add_action(Action::Expand);
                node.add_action(Action::Collapse);
            }
        });
        (picked, open)
    }
}

/// The list of values a pressed control opens under itself: the light menu, one row a value, the
/// chosen one in bold with a check mark. A [`Dropdown`] opens one; so does a value drawn another
/// way, as a chip that says what it is.
#[derive(Debug)]
pub struct ValueList<'a, T> {
    look: &'a Look,
    options: &'a [(T, ScreenText)],
    /// The index of the value chosen; none when it is none of the values.
    chosen: Option<usize>,
    headings: &'a [(usize, ScreenText)],
    lines: &'a [usize],
    toggles: &'a [ToggleOption],
    /// How wide the list is at least.
    width: f32,
}

impl<'a, T: Clone> ValueList<'a, T> {
    /// The list of `options`, the one at `chosen` checked, at least `width` wide.
    #[must_use]
    pub fn new(
        look: &'a Look,
        options: &'a [(T, ScreenText)],
        chosen: Option<usize>,
        width: f32,
    ) -> Self {
        ValueList {
            look,
            options,
            chosen,
            headings: &[],
            lines: &[],
            toggles: &[],
            width,
        }
    }

    /// Writes `headings` over the values at their indices and draws a line over those at `lines`.
    fn divided(mut self, headings: &'a [(usize, ScreenText)], lines: &'a [usize]) -> Self {
        self.headings = headings;
        self.lines = lines;
        self
    }

    /// Makes the values `toggles` names turn something on or off.
    fn toggles(mut self, toggles: &'a [ToggleOption]) -> Self {
        self.toggles = toggles;
        self
    }

    /// Draws the list under `response` while it is open, and answers the value pressed in it. A
    /// press on `response` opens and closes it. A list the window has no room for beside
    /// `response` scrolls, and opens on the chosen value.
    pub fn show(self, response: &Response) -> Option<T> {
        let opens = !Popup::is_id_open(&response.ctx, Popup::default_response_id(response));
        let mut picked = None;
        // A press in the list closes it only on an option (each pick closes it): a heading
        // pressed leaves it open.
        Popup::menu(response)
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .frame(menu_frame(MenuKind::Light, colors_of(&response.ctx)))
            .gap(LIST_GAP)
            .width(self.width)
            .show(|ui| {
                // Rows stand one under the next with no gap, as the mockup's `.vw-ddm` draws them.
                ui.spacing_mut().item_spacing.y = 0.0;
                // As wide as asked for, less the list's border.
                ui.set_min_width(self.width - 2.0 * LINE_WIDTH);
                let room = list_room(ui, response);
                if self.height_over(ui, self.options.len()) <= room {
                    picked = self.rows(ui);
                    return;
                }
                let mut list = ScrollArea::vertical().max_height(room);
                if let Some(chosen) = self.chosen.filter(|_| opens) {
                    // The chosen name in the middle of the list.
                    let above = self.height_over(ui, chosen);
                    list = list
                        .vertical_scroll_offset((above - (room - row_height(ui)) / 2.0).max(0.0));
                }
                picked = list.show(ui, |ui| self.rows(ui)).inner;
            });
        picked
    }

    /// The height of the values before the one at `index`, with every heading and line up to it.
    fn height_over(&self, ui: &Ui, index: usize) -> f32 {
        let headings = self.headings.iter().filter(|(at, _)| *at <= index).count();
        let lines = self.lines.iter().filter(|at| **at <= index).count();
        (index + headings) as f32 * row_height(ui)
            + lines as f32 * separator_height(ui, MenuKind::Light)
    }

    /// The rows of the list, and the value pressed in one.
    fn rows(&self, ui: &mut Ui) -> Option<T> {
        let mut picked = None;
        for (index, (value, name)) in self.options.iter().enumerate() {
            if self.lines.contains(&index) {
                menu_separator(ui, MenuKind::Light);
            }
            for (_, heading) in self.headings.iter().filter(|(at, _)| *at == index) {
                menu_heading(ui, MenuKind::Light, heading);
            }
            let row = MenuItem::new(self.look, MenuKind::Light, name.clone());
            let row = match self.toggles.iter().find(|t| t.at == index) {
                Some(toggle) => row.toggled(toggle.on).enabled(toggle.enabled),
                None => row.checked(self.chosen == Some(index)),
            };
            if ui.add(row).clicked() {
                picked = Some(value.clone());
                // A pick closes the list however it was made: a screen reader's press is
                // not a pointer click the list closes on by itself.
                ui.close();
            }
        }
        picked
    }
}

/// The height of a row of the list.
fn row_height(ui: &Ui) -> f32 {
    let font = FontId::new(MenuKind::Light.text_size(ui), FontFamily::Proportional);
    let text = ui.ctx().fonts_mut(|f| f.row_height(&font));
    (text + MenuKind::Light.padding(ui).1 * 2.0).max(Metrics::of(ui).min_target)
}

/// The height the rows can take beside the box: on the side of it with more room, where the
/// popup opens a list too high for the other.
fn list_room(ui: &Ui, response: &Response) -> f32 {
    let window = ui.ctx().content_rect();
    let below = window.bottom() - response.rect.bottom();
    let above = response.rect.top() - window.top();
    let frame = menu_frame(MenuKind::Light, colors(ui))
        .total_margin()
        .sum()
        .y;
    // The list's edge stays off the window's.
    (below.max(above) - LIST_GAP - frame - LINE_WIDTH).max(row_height(ui))
}

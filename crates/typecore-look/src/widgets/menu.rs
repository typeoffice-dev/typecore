//! Popovers and menus: the light one of the window (viewer.md 「위젯」 팝오버와 메뉴) and the
//! dark one of a dark view and the show controls (viewer.md 「치수」 발표자 보기 · 메뉴).

use std::mem;

use egui::containers::menu::{MenuConfig, SubMenu, menu_style};
use egui::style::StyleModifier;
use egui::{
    Align, Color32, CornerRadius, FontFamily, FontId, Frame, Id, Label, Layout, Popup, PopupAnchor,
    PopupKind, Rect, RectAlign, Response, Role, Sense, SetOpenCommand, Stroke, Tooltip, Ui, Widget,
    WidgetInfo, pos2, vec2,
};
use typecore_l10n::ScreenText;

use super::button::Button;
use super::{describe as describe_under, line, line_cut, name};
use crate::Look;
use crate::fonts::bold;
use crate::form;
use crate::icons::{Icon, IconSize};
use crate::palette::{Palette, colors, colors_of};
use crate::tokens::{LINE_WIDTH, dark_menu, menu, popover, text};

/// Which menu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MenuKind {
    /// White, with a `#D0D0D0` border and a corner radius of 8.
    #[default]
    Light,
    /// `#2B2B2B`, with a `#3D3D3D` border, a corner radius of 10 and 13 point names.
    Dark,
}

struct Metrics {
    text: f32,
    shortcut: f32,
    padding: (f32, f32),
    min_width: f32,
    ink: Color32,
    faint: Color32,
    hover: Color32,
    separator: Color32,
    separator_margin: f32,
}

impl Metrics {
    /// The height of a row whose words are `words` high, in `ui`'s form.
    fn row_height(&self, ui: &Ui, words: f32) -> f32 {
        (self.padding.1 * 2.0 + words).max(form::Metrics::of(ui).min_target)
    }
}

impl MenuKind {
    /// The sizes of a menu of this kind in `ui`'s form: at the touch sizes its rows' names are
    /// larger or smaller than the pointer's to fit their 44 point rows (mockup `.vk-win
    /// .popmenu.vk-menu`, `.vk-full .vk-menu.popmenu`).
    fn metrics_in(self, ui: &Ui) -> Metrics {
        let mut m = self.metrics(colors(ui));
        if form::Metrics::of(ui).touch() {
            match self {
                MenuKind::Light => {
                    m.text = menu::TOUCH_LIGHT_TEXT;
                    m.padding.0 = menu::TOUCH_LIGHT_PADDING;
                }
                MenuKind::Dark => {
                    m.text = menu::TOUCH_DARK_TEXT;
                    m.shortcut = menu::TOUCH_DARK_SHORTCUT;
                    m.padding.0 = menu::TOUCH_DARK_PADDING;
                    m.min_width = menu::TOUCH_DARK_MIN_WIDTH;
                }
            }
        }
        m
    }

    /// The size of a row's name in a menu of this kind in `ui`'s form.
    #[must_use]
    pub fn text_size(self, ui: &Ui) -> f32 {
        self.metrics_in(ui).text
    }

    /// The colour of a row's name in a menu of this kind in `ui`'s form.
    #[must_use]
    pub fn text_color(self, ui: &Ui) -> Color32 {
        self.metrics_in(ui).ink
    }

    /// The space a row keeps around its content, across and down, in `ui`'s form.
    #[must_use]
    pub fn padding(self, ui: &Ui) -> (f32, f32) {
        self.metrics_in(ui).padding
    }

    /// The height of a row that holds a name alone, in `ui`'s form: a menu that draws only the
    /// rows in view places the others by it.
    #[must_use]
    pub fn row_height(self, ui: &Ui) -> f32 {
        let m = self.metrics_in(ui);
        let font = FontId::proportional(m.text);
        let words = ui.painter().layout_no_wrap(String::new(), font, m.ink);
        m.row_height(ui, words.size().y)
    }

    fn metrics(self, p: &Palette) -> Metrics {
        match self {
            // Rows and separators: mockup `.vw-ddm div`, `.popmenu hr`, `.popmenu small`.
            MenuKind::Light => Metrics {
                text: text::BODY,
                shortcut: text::MENU_SHORTCUT,
                padding: menu::LIGHT_PADDING,
                min_width: menu::LIGHT_MIN_WIDTH,
                ink: p.ink,
                faint: p.ink_3,
                hover: p.menu_hover,
                separator: p.line_soft,
                separator_margin: menu::LIGHT_SEPARATOR_MARGIN,
            },
            // viewer.md 「치수」 발표자 보기 · 메뉴; the separator's margin is the mockup's
            // `.vw-menu hr`.
            MenuKind::Dark => Metrics {
                text: text::DARK_MENU,
                shortcut: text::DARK_MENU_SHORTCUT,
                padding: menu::DARK_PADDING,
                min_width: menu::DARK_MIN_WIDTH,
                ink: dark_menu::TEXT,
                faint: dark_menu::SHORTCUT,
                hover: dark_menu::BORDER,
                separator: dark_menu::BORDER,
                separator_margin: menu::DARK_SEPARATOR_MARGIN,
            },
        }
    }
}

/// The frame of a popover or menu of `kind`: its fill, border, corner, shadow and the space
/// above and below its rows (mockup `.vw-ddm` and `.vw-menu`).
pub fn menu_frame(kind: MenuKind, p: &Palette) -> Frame {
    match kind {
        MenuKind::Light => Frame::new()
            .fill(p.panel)
            .stroke(Stroke::new(LINE_WIDTH, p.popover_border))
            .corner_radius(CornerRadius::same(popover::RADIUS))
            .shadow(popover::SHADOW)
            .inner_margin(popover::MARGIN),
        MenuKind::Dark => Frame::new()
            .fill(dark_menu::FILL)
            .stroke(Stroke::new(LINE_WIDTH, dark_menu::BORDER))
            .corner_radius(CornerRadius::same(menu::DARK_RADIUS))
            .shadow(menu::DARK_SHADOW)
            .inner_margin(menu::DARK_MARGIN),
    }
}

/// The horizontal line between groups of menu rows (viewer.md 「위젯」 구분선).
pub fn menu_separator(ui: &mut Ui, kind: MenuKind) -> Response {
    let m = kind.metrics_in(ui);
    // As wide as the rows above it, or the whole menu when it lays its rows out justified.
    let width = if ui.layout().horizontal_justify() {
        ui.available_width()
    } else {
        ui.min_rect().width().max(m.min_width)
    };
    let (rect, response) =
        ui.allocate_exact_size(vec2(width, separator_height(ui, kind)), Sense::hover());
    ui.painter().hline(
        rect.x_range(),
        rect.center().y,
        Stroke::new(LINE_WIDTH, m.separator),
    );
    response
}

/// The height [`menu_separator`] takes.
pub(super) fn separator_height(ui: &Ui, kind: MenuKind) -> f32 {
    1.0 + kind.metrics_in(ui).separator_margin * 2.0
}

/// The name of a group of menu rows, standing over the group's first row (a 재질 list's
/// 「기본」 · 「특수 효과」 · 「반투명」): drawn in the menu's faint ink and bold, not pressed, not
/// reached by the keyboard, and read by screen readers as a heading named `text`.
pub fn menu_heading(ui: &mut Ui, kind: MenuKind, text: &ScreenText) -> Response {
    let m = kind.metrics_in(ui);
    let galley = line(ui, text, m.text, bold(), m.faint);
    let mut width = (m.padding.0 * 2.0 + galley.size().x).max(m.min_width);
    if ui.layout().horizontal_justify() {
        width = width.max(ui.available_width());
    }
    let height = m.padding.1 * 2.0 + galley.size().y;
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter().galley(
            pos2(
                rect.left() + m.padding.0,
                rect.center().y - galley.size().y / 2.0,
            ),
            galley,
            m.faint,
        );
    }
    let label = text.as_str().to_string();
    response.widget_info(move || WidgetInfo::labeled(Role::Heading, true, label.clone()));
    response
}

/// The name over a list's rows (command search's list headed by the command that waits for its
/// choice; mockup `.dropmenu .h`): drawn small in the faint ink, not pressed, not reached by the
/// keyboard, and read by screen readers as a heading named `text`.
pub fn list_heading(ui: &mut Ui, text: &ScreenText) -> Response {
    let ink = colors(ui).ink_3;
    let galley = line(
        ui,
        text,
        menu::LIST_HEADING_TEXT,
        FontFamily::Proportional,
        ink,
    );
    let pad = menu::LIST_HEADING_PADDING;
    let mut width = pad.sum().x + galley.size().x;
    if ui.layout().horizontal_justify() {
        width = width.max(ui.available_width());
    }
    let height = pad.sum().y + galley.size().y;
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter().galley(
            pos2(
                rect.left() + f32::from(pad.left),
                rect.top() + f32::from(pad.top),
            ),
            galley,
            ink,
        );
    }
    let label = text.as_str().to_string();
    response.widget_info(move || WidgetInfo::labeled(Role::Heading, true, label.clone()));
    response
}

/// The light menu a secondary click on `response` opens at the pointer (viewer.md 「위젯」
/// 바로 가기 메뉴; mockup `.vw-ddm`), a row for each of `rows` with its shortcut, a disabled
/// row drawn faint. Escape or a press outside closes it, as a pressed row does. Answers the
/// index of the row pressed this frame.
pub fn context_menu(look: &Look, response: &Response, rows: &[ContextRow]) -> Option<usize> {
    let items: Vec<ContextItem<usize>> = rows
        .iter()
        .enumerate()
        .map(|(i, row)| ContextItem::row(i, row.clone()))
        .collect();
    context_menu_items(look, response, &items)
}

/// An entry of a shortcut menu drawn by [`context_menu_items`]: a row the app names by `id`,
/// a line between groups of rows, or a row that opens a submenu of its own entries while the
/// pointer rests on it (mockup `mi(.., { k: "›" })`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ContextItem<R> {
    /// A row; pressing it answers `id`.
    Row {
        id: R,
        row: ContextRow,
        icon: Option<Icon>,
        /// A word at the row's right end ([`MenuItem::mark`]).
        mark: Option<ScreenText>,
        /// The row's check mark, for one of a choice or one that turns something on or off. It
        /// stands in the icon's place, and every row of its menu keeps that place.
        checked: Option<RowCheck>,
    },
    /// The line between two groups of rows.
    Separator,
    /// A row that opens `items`; its own `shortcut` is not drawn (the chevron stands there).
    Submenu {
        row: ContextRow,
        icon: Option<Icon>,
        items: Vec<ContextItem<R>>,
    },
}

impl<R> ContextItem<R> {
    /// The row `row` answering `id`, without an icon.
    #[must_use]
    pub fn row(id: R, row: ContextRow) -> Self {
        ContextItem::Row {
            id,
            row,
            icon: None,
            mark: None,
            checked: None,
        }
    }
}

/// What an open menu answers in a frame, each row by its `id`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuAnswer<R> {
    pub pressed: Option<R>,
    /// The row under the pointer, or the one that has the keyboard; a dimmed row too.
    pub pointed: Option<R>,
}

impl<R> Default for MenuAnswer<R> {
    fn default() -> Self {
        MenuAnswer {
            pressed: None,
            pointed: None,
        }
    }
}

impl<R: Copy> MenuAnswer<R> {
    /// Takes what is done this frame with the row `id`, drawn as `row`; whether it was pressed.
    pub fn note(&mut self, id: R, row: &Response) -> bool {
        if row.contains_pointer() || row.has_focus() {
            self.pointed = Some(id);
        }
        let pressed = row.clicked();
        if pressed {
            self.pressed = Some(id);
        }
        pressed
    }

    /// Takes the answer of a submenu, each of its rows named by `id`.
    pub fn take<S>(&mut self, submenu: MenuAnswer<S>, id: impl Fn(S) -> R) {
        self.pointed = submenu.pointed.map(&id).or(self.pointed);
        self.pressed = submenu.pressed.map(&id).or(self.pressed);
    }
}

/// The light menu a secondary click on `response` opens at the pointer, holding `items`: rows,
/// lines between groups and submenus. Answers the `id` of the row pressed, in the menu or in one
/// of its submenus. A line at the start or the end of a menu, or next to another, is not drawn.
pub fn context_menu_items<R: Copy>(
    look: &Look,
    response: &Response,
    items: &[ContextItem<R>],
) -> Option<R> {
    context_menu_answer(look, response, items).pressed
}

/// [`context_menu_items`] that also answers the row pointed at, for an app that shows what the row
/// would do before it is pressed.
pub fn context_menu_answer<R: Copy>(
    look: &Look,
    response: &Response,
    items: &[ContextItem<R>],
) -> MenuAnswer<R> {
    let frame = menu_frame(MenuKind::Light, colors_of(&response.ctx));
    let shown = Popup::context_menu(response)
        .frame(frame)
        .show(|ui| menu_entries(look, ui, items));
    shown.map(|shown| shown.inner).unwrap_or_default()
}

/// [`context_menu_answer`] for something the app draws itself on the layer of `ui`, which is no
/// widget: the menu `id` stands at `at`, a box on the screen it opens under, or over where there is
/// no room under it, or [`PopupAnchor::PointerFixed`], where the pointer was as it opened. It opens
/// in a frame told so by `opens` and closes as every menu does; none while it is closed.
pub fn context_menu_at<R: Copy>(
    look: &Look,
    ui: &Ui,
    id: Id,
    at: impl Into<PopupAnchor>,
    opens: bool,
    items: &[ContextItem<R>],
) -> Option<MenuAnswer<R>> {
    let shown = Popup::new(id, ui.ctx().clone(), at, ui.layer_id())
        .kind(PopupKind::Menu)
        .layout(Layout::top_down_justified(Align::Min))
        .style(menu_style)
        .frame(menu_frame(MenuKind::Light, colors(ui)))
        .open_memory(opens.then_some(SetOpenCommand::Bool(true)))
        .show(|ui| menu_entries(look, ui, items))?;
    Some(shown.inner)
}

/// Draws `items` as the rows of the menu `ui` stands in, and answers what is done with them.
fn menu_entries<R: Copy>(look: &Look, ui: &mut Ui, items: &[ContextItem<R>]) -> MenuAnswer<R> {
    ui.spacing_mut().item_spacing.y = 0.0;
    // A menu with an icon or a check on any row keeps its place on every row (mockup
    // `mi("", ..)`).
    let icons = items.iter().any(|i| {
        matches!(
            i,
            ContextItem::Row { icon: Some(_), .. }
                | ContextItem::Row {
                    checked: Some(_),
                    ..
                }
                | ContextItem::Submenu { icon: Some(_), .. }
        )
    });
    let mut answer = MenuAnswer::default();
    let mut line = false;
    let mut drawn = false;
    for item in items {
        if matches!(item, ContextItem::Separator) {
            line = drawn;
            continue;
        }
        if mem::take(&mut line) {
            menu_separator(ui, MenuKind::Light);
        }
        drawn = true;
        match item {
            ContextItem::Separator => {}
            ContextItem::Row {
                id,
                row,
                icon,
                mark,
                checked,
            } => {
                let mut entry = MenuItem::new(look, MenuKind::Light, row.text.clone())
                    .enabled(row.enabled)
                    .reason(row.reason.clone());
                if let Some(s) = &row.shortcut {
                    entry = entry.shortcut(s.clone());
                }
                if let Some(check) = checked {
                    entry = entry.check(*check);
                }
                if let Some(word) = mark {
                    entry = entry.mark(word.clone());
                }
                entry = match icon {
                    Some(i) => entry.icon(*i),
                    None if icons => entry.icon_place(),
                    None => entry,
                };
                let response = ui.add(entry);
                if answer.note(*id, &response) {
                    // A row pressed by a screen reader is no pointer click: close the menu here.
                    ui.close();
                }
            }
            ContextItem::Submenu { row, icon, items } => {
                let mut entry = MenuItem::new(look, MenuKind::Light, row.text.clone())
                    .enabled(row.enabled)
                    .reason(row.reason.clone())
                    .submenu();
                entry = match icon {
                    Some(i) => entry.icon(*i),
                    None if icons => entry.icon_place(),
                    None => entry,
                };
                let opener = ui.add(entry);
                if row.enabled {
                    let inner = light_submenu(ui, &opener, |ui| {
                        let inner = menu_entries(look, ui, items);
                        if inner.pressed.is_some() {
                            ui.close();
                        }
                        inner
                    });
                    answer.take(inner.unwrap_or_default(), |id| id);
                }
            }
        }
    }
    answer
}

/// Opens the submenu of the light menu's row `opener` (a [`MenuItem`] made a submenu row)
/// while the pointer is on it or on the submenu, drawing `add` in it; what `add` answered in a
/// frame it was drawn. A menu an app draws row by row (a ribbon colour button's) opens its
/// submenus through it, so every submenu has the light menu's frame.
pub fn light_submenu<R>(
    ui: &mut Ui,
    opener: &Response,
    add: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    let config = MenuConfig::default().style(light_menu_style(colors(ui)));
    SubMenu::new()
        .config(config)
        .show(ui, opener, add)
        .map(|shown| shown.inner)
}

/// The style a submenu of the light menu is drawn in: egui frames a submenu from its style,
/// so its fill, border, corner, shadow and margin are those of [`menu_frame`]'s light menu.
fn light_menu_style(p: &Palette) -> StyleModifier {
    let (fill, border) = (p.panel, p.popover_border);
    StyleModifier::new(move |style| {
        style.visuals.window_fill = fill;
        style.visuals.window_stroke = Stroke::new(LINE_WIDTH, border);
        style.visuals.menu_corner_radius = CornerRadius::same(popover::RADIUS);
        style.visuals.popup_shadow = popover::SHADOW;
        style.spacing.menu_margin = popover::MARGIN;
    })
}

/// A row of a [`context_menu`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContextRow {
    pub text: ScreenText,
    pub shortcut: Option<ScreenText>,
    pub enabled: bool,
    /// Why the row is disabled, shown under the pointer; none for a row the app gives no
    /// reason for.
    pub reason: Option<ScreenText>,
}

/// The check mark of a menu row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowCheck {
    /// One of a choice ([`MenuItem::checked`]).
    Choice(bool),
    /// A row that turns something on or off ([`MenuItem::toggled`]).
    Toggle(bool),
}

/// A menu row: an optional icon, its name with an optional line under it, and its shortcut at
/// the right end.
#[derive(Debug)]
pub struct MenuItem<'a> {
    look: &'a Look,
    kind: MenuKind,
    text: ScreenText,
    detail: Option<ScreenText>,
    icon: Option<Icon>,
    shortcut: Option<ScreenText>,
    mark: Option<ScreenText>,
    checked: Option<bool>,
    /// Whether a checked row stands for a choice of one (its name bold) or for something shown
    /// or hidden (its name in its usual weight).
    toggle: bool,
    enabled: bool,
    reason: Option<ScreenText>,
    submenu: bool,
    icon_place: bool,
    widest: f32,
}

impl<'a> MenuItem<'a> {
    /// The row `text` of a `kind` menu.
    #[must_use]
    pub fn new(look: &'a Look, kind: MenuKind, text: ScreenText) -> Self {
        MenuItem {
            look,
            kind,
            text,
            detail: None,
            icon: None,
            shortcut: None,
            mark: None,
            checked: None,
            toggle: false,
            enabled: true,
            reason: None,
            submenu: false,
            icon_place: false,
            widest: f32::INFINITY,
        }
    }

    /// Asks for no more than `width` for the row: a name that needs more (a title a document
    /// writes) ends in an ellipsis, and the whole of it stands under the pointer.
    #[must_use]
    pub fn at_most(mut self, width: f32) -> Self {
        self.widest = width;
        self
    }

    /// Keeps the place of an icon before the name of a row drawn without one, so its name lines
    /// up under the names of the rows of its menu that have icons.
    #[must_use]
    pub fn icon_place(mut self) -> Self {
        self.icon_place = true;
        self
    }

    /// Makes the row open a submenu: a chevron stands at its right end in place of a shortcut.
    #[must_use]
    pub fn submenu(mut self) -> Self {
        self.submenu = true;
        self.shortcut = None;
        self.mark = None;
        self
    }

    /// Draws `detail` under the name, small and faint: what the row does where its name alone
    /// does not say (mockup `.popmenu small`). A screen reader reads it as the row's
    /// description.
    #[must_use]
    pub fn detail(mut self, detail: ScreenText) -> Self {
        self.detail = Some(detail);
        self
    }

    /// Draws `icon` before the name.
    #[must_use]
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Shows `shortcut` at the right end: the command's key as the command list writes it
    /// (「⌘P」, 「Esc」).
    #[must_use]
    pub fn shortcut(mut self, shortcut: ScreenText) -> Self {
        self.shortcut = Some(shortcut);
        self
    }

    /// Shows `mark` at the right end in place of a shortcut: a word for what the row is among
    /// the others (「추천」). A screen reader reads it as the row's description.
    #[must_use]
    pub fn mark(mut self, mark: ScreenText) -> Self {
        self.mark = Some(mark);
        self
    }

    /// Makes the row one of a choice: the chosen row (`true`) shows a check mark before its name
    /// in bold, the others keep the space blank so the names line up (mockup `.vw-ddm div.on`).
    #[must_use]
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }

    /// Makes the row turn something on or off: a check mark before its name while it is on, the
    /// name in its usual weight either way, the place of the mark kept on every row (PowerPoint
    /// 16.114's 「빠른 실행 도구 모음 사용자 지정」 menu, measured).
    #[must_use]
    pub fn toggled(mut self, on: bool) -> Self {
        self.checked = Some(on);
        self.toggle = true;
        self
    }

    /// Gives the row the check mark `check`.
    #[must_use]
    pub fn check(self, check: RowCheck) -> Self {
        match check {
            RowCheck::Choice(chosen) => self.checked(chosen),
            RowCheck::Toggle(on) => self.toggled(on),
        }
    }

    /// Whether the row can be pressed; a disabled row draws faint.
    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Why a disabled row cannot be pressed, shown beside the menu at the row's height while the
    /// pointer rests on the row (mockup 「흐린 명령의 이유」, [`why_disabled_beside`]).
    #[must_use]
    pub fn reason(mut self, reason: Option<ScreenText>) -> Self {
        self.reason = reason;
        self
    }
}

impl Widget for MenuItem<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let m = self.kind.metrics_in(ui);
        let ink = if self.enabled { m.ink } else { m.faint };
        let family = match (self.checked, self.toggle) {
            (Some(true), false) => bold(),
            _ => FontFamily::Proportional,
        };
        let detail = self
            .detail
            .as_ref()
            .map(|d| line(ui, d, m.shortcut, FontFamily::Proportional, m.faint));
        let shortcut = self
            .mark
            .as_ref()
            .or(self.shortcut.as_ref())
            .map(|s| line(ui, s, m.shortcut, FontFamily::Proportional, m.faint));
        // At the touch sizes the checked row is filled in place of its checkmark, and no row
        // keeps the checkmark's place (mockup `.vk-full .vk-menu.popmenu`).
        let touch = form::Metrics::of(ui).touch();
        let icon = match (self.kind, touch) {
            (MenuKind::Dark, true) => IconSize::S20,
            _ => IconSize::S16,
        };
        let mark = match touch {
            true => None,
            false => self.checked.map(|_| Icon::Checkmark),
        };
        let icon_width = match self.icon.or(mark).is_some() || self.icon_place {
            true => f32::from(icon.points()) + menu::ICON_GAP,
            false => 0.0,
        };
        let chevron = f32::from(IconSize::S16.points());
        let shortcut_width = match (&shortcut, self.submenu) {
            (Some(g), _) => menu::SHORTCUT_GAP + g.size().x,
            (None, true) => menu::SHORTCUT_GAP + chevron,
            (None, false) => 0.0,
        };
        let ends = m.padding.0 * 2.0 + icon_width + shortcut_width;
        let font = FontId::new(m.text, family);
        let galley = line_cut(
            ui,
            self.text.as_str(),
            font,
            ink,
            (self.widest - ends).max(0.0),
        );
        let cut = galley.elided;
        let words = match &detail {
            Some(d) => vec2(
                galley.size().x.max(d.size().x),
                galley.size().y + d.size().y,
            ),
            None => galley.size(),
        };
        let content = ends + words.x;
        // A row is as wide as the widest row of its menu when the menu lays its rows out
        // justified, as egui's menus do.
        let mut width = content.max(m.min_width);
        if ui.layout().horizontal_justify() {
            width = width.max(ui.available_width());
        }
        let height = m.row_height(ui, words.y);
        let sense = if self.enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(vec2(width, height), sense);
        if ui.is_rect_visible(rect) {
            let filled = touch && self.checked == Some(true);
            if (self.enabled && response.hovered()) || filled {
                ui.painter().rect_filled(rect, 0.0, m.hover);
            }
            let mut x = rect.left() + m.padding.0;
            if let Some(i) = self.icon.or(mark.filter(|_| self.checked == Some(true))) {
                let side = f32::from(icon.points());
                self.look.paint_icon(
                    ui,
                    i,
                    icon,
                    pos2(x, rect.center().y - side / 2.0),
                    m.ink,
                    self.enabled,
                );
            }
            // A row with an icon place keeps it whether the icon is drawn or not, so an
            // unchecked row's name stands under the checked one's (mockup `.vw-ddm div > i`).
            x += icon_width;
            // The name and the line under it stand together in the middle of the row.
            let top = rect.center().y - words.y / 2.0;
            let below = top + galley.size().y;
            ui.painter().galley(pos2(x, top), galley, ink);
            if let Some(d) = detail {
                ui.painter().galley(pos2(x, below), d, m.faint);
            }
            if let Some(g) = shortcut {
                let at = pos2(
                    rect.right() - m.padding.0 - g.size().x,
                    rect.center().y - g.size().y / 2.0,
                );
                ui.painter().galley(at, g, m.faint);
            }
            if self.submenu {
                let at = pos2(
                    rect.right() - m.padding.0 - chevron,
                    rect.center().y - chevron / 2.0,
                );
                self.look.paint_icon(
                    ui,
                    Icon::ChevronRight,
                    IconSize::S16,
                    at,
                    m.faint,
                    self.enabled,
                );
            }
        }
        match self.checked {
            Some(checked) => {
                let label = self.text.as_str().to_owned();
                let role = match self.toggle {
                    true => Role::MenuItemCheckBox,
                    false => Role::MenuItemRadio,
                };
                response.widget_info(move || {
                    WidgetInfo::selected(role, self.enabled, checked, label.clone())
                });
            }
            None => name(&response, Role::Button, self.enabled, &self.text),
        }
        // A dimmed row's reason is its description where it has one.
        if let Some(detail) = self.detail.as_ref().or(self.mark.as_ref())
            && (self.enabled || self.reason.is_none())
        {
            describe_under(&response, detail);
        }
        match (self.enabled, self.reason) {
            (false, Some(reason)) => {
                // The menu stands around the rows: their room and the frame's margin and border.
                let menu = ui.max_rect() + menu_frame(self.kind, colors(ui)).total_margin();
                why_disabled_beside(response, reason, menu)
            }
            _ if cut => response.on_hover_text(self.text.as_str()),
            _ => response,
        }
    }
}

/// `response` of a disabled control, telling `reason` under the pointer and to a screen reader
/// (the node's description): a disabled control senses hover only, so the tip shows while the
/// pointer rests on it. Every dimmed control of either app that knows why it is dimmed tells it
/// through this.
pub fn why_disabled(response: Response, reason: ScreenText) -> Response {
    response.on_hover_text(reason.as_str())
}

/// [`why_disabled`] followed by a button named `remedy`, which does what makes the control
/// usable (「섹션이 없습니다」, 「섹션 추가」). The tip stays while the pointer is on its way to the
/// button or over it. Whether the button was pressed.
pub fn why_disabled_with(
    response: &Response,
    look: &Look,
    reason: &ScreenText,
    remedy: ScreenText,
) -> bool {
    describe(response, reason.as_str());
    Tooltip::for_enabled(response)
        .show(|ui| {
            ui.set_max_width(ui.spacing().tooltip_width);
            ui.add(Label::new(reason.as_str()));
            ui.add(Button::secondary(look, remedy).in_row()).clicked()
        })
        .is_some_and(|tip| tip.inner)
}

/// [`why_disabled`] for a row of a menu standing in `menu`: the reason stands beside the menu
/// at the row's height, right of it, or left of it where the window leaves no room on the right
/// (mockup 「리본과 창 · 흐린 명령의 이유」 and 「리본과 창 · 명령 검색」), so it covers none of the
/// menu's rows.
pub fn why_disabled_beside(response: Response, reason: ScreenText, menu: Rect) -> Response {
    describe(&response, reason.as_str());
    let beside = Rect::from_x_y_ranges(menu.x_range(), response.rect.y_range());
    let mut tip = Tooltip::for_enabled(&response);
    tip.popup = tip
        .popup
        .anchor(beside)
        .align(RectAlign::RIGHT_START)
        .align_alternatives(&[RectAlign::LEFT_START])
        .gap(menu::REASON_GAP);
    tip.show(|ui| {
        ui.set_max_width(ui.spacing().tooltip_width);
        ui.add(Label::new(reason.as_str()));
    });
    response
}

/// Gives `response`'s node `text` as its description, as a tip shown on hover does, and as its
/// name when it has none.
fn describe(response: &Response, text: &str) {
    if !response.ctx.has_accesskit_node(response.id) {
        return;
    }
    response.ctx.accesskit_node_builder(response.id, |node| {
        if node.description().is_none() {
            node.set_description(text);
        }
        if node.role() != Role::Label
            && node.labelled_by().is_empty()
            && node.label().is_none_or(str::is_empty)
        {
            node.set_label(text);
        }
    });
}

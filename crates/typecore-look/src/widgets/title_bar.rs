//! The title bar an app draws itself when its window lets the content run under the system's
//! title bar (viewer.md 「창 구성」 제목 표시줄: macOS draws the window buttons, the app the rest):
//! the room the window buttons take, the app's buttons after them, and the document's name
//! with its state centred on the window; the reading view's bar is white and shows its title
//! from the window buttons' room on. Dragging the bar moves the window and a double click zooms
//! it; the bar answers both and the app sends the window its commands.

use std::mem;

use egui::accesskit::Action;
use egui::{
    Align, Color32, Context, FontFamily, Layout, Popup, Rect, RectAlign, Response, Role, Sense, Ui,
    UiBuilder, ViewportCommand, WidgetInfo, pos2, vec2,
};
use typecore_l10n::{SHOWN_LINE, ScreenText, shown};

use super::command_bar::ToolbarCommand;
use super::menu::{MenuItem, MenuKind, menu_frame, menu_heading};
use super::toolbar::ToolbarButton;
use super::{describe, line, line_within};
use crate::Look;
use crate::front;
use crate::icons::{Icon, IconSize};
use crate::palette::{Palette, colors};
use crate::tokens::behind;
use crate::tokens::dark::{self, TITLE_HEIGHT};
use crate::tokens::text;
use crate::tokens::window::{
    TITLE_BAR_HEIGHT, TITLE_BUTTONS_LEFT, TITLE_GAP, TITLE_LIST, TITLE_MENU_GAP,
};

/// What the title bar's user did this frame.
#[derive(Debug)]
pub struct TitleBarResponse<A> {
    /// The action of the button pressed.
    pub pressed: Option<A>,
    /// The bar began to be dragged: the window follows the pointer from here.
    pub drag_started: bool,
    /// The bar was double-clicked: the window zooms, or returns from its zoom.
    pub double_clicked: bool,
    /// The row of the 「…」 menu pressed ([`TitleBar::more`]): the command at that place is to
    /// be shown if it is hidden and hidden if it is shown.
    pub toggled: Option<usize>,
    /// The chevron beside a button ([`TitleBar::list_beside`]), for the list the app opens
    /// under it.
    pub list: Option<Response>,
}

impl<A> TitleBarResponse<A> {
    /// Moves the window the way the bar asked: a drag that started moves it with the pointer, a
    /// double click zooms it or returns it from its zoom; the button pressed, for the app to run.
    pub fn move_window(self, ctx: &Context) -> Option<A> {
        if self.drag_started {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if self.double_clicked {
            let zoomed = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!zoomed));
        }
        self.pressed
    }
}

/// The 「…」 after the bar's buttons and the menu it opens: under a title row that presses nothing,
/// a row for each command the bar can show, checked while the bar shows it (viewer.md 「치수」
/// 창 · 제목 표시줄 단추).
#[derive(Debug)]
pub struct TitleMore {
    /// The button's name: its tooltip and what a screen reader reads.
    pub name: ScreenText,
    /// The menu's title row.
    pub title: ScreenText,
    /// Each command's name and whether the bar shows it, in the menu's order.
    pub rows: Vec<(ScreenText, bool)>,
}

/// The title bar: `buttons` after the window buttons' room, and the document `icon`, its name and
/// its state (「· 읽기 전용」) in the middle of the window (mockup `titlebar`, `.doc-title`). The
/// name is cut with an ellipsis, its whole text the tooltip, when the window leaves it too little
/// room; the state is never cut. What the app draws over the bar's right end (the editor's find
/// and command search) keeps its room ([`TitleBar::keep_right`]): the title moves left of it,
/// then its name is cut.
#[derive(Debug)]
pub struct TitleBar<'a, A> {
    look: &'a Look,
    window_buttons: f32,
    buttons: Vec<ToolbarCommand<A>>,
    icon: Icon,
    /// The app's name, or the document's as its author wrote it.
    name: String,
    state: Option<ScreenText>,
    /// A slim bar: white, its title from the window buttons' room on (a window view's).
    slim: bool,
    /// A slim bar on the dark panel's colour.
    dark: bool,
    /// The part under it continues its colour with no line between them (the editor's tab row).
    joined: bool,
    /// The room at the right end that the app draws over and the title stays out of.
    right: f32,
    /// The 「…」 after the buttons, when the app lets the bar's commands be chosen.
    more: Option<TitleMore>,
    /// The place of the button a list stands beside, and the name of its chevron.
    list: Option<(usize, ScreenText)>,
}

impl<'a, A: Clone> TitleBar<'a, A> {
    /// The bar naming the app `name` (nothing is open), leaving `window_buttons` points at its
    /// left end to the system's window buttons.
    #[must_use]
    pub fn new(look: &'a Look, window_buttons: f32, name: ScreenText) -> Self {
        TitleBar::written(look, window_buttons, name.as_str())
    }

    /// The bar naming the document `name`, as its author wrote it.
    #[must_use]
    pub fn written(look: &'a Look, window_buttons: f32, name: impl Into<String>) -> Self {
        TitleBar {
            look,
            window_buttons,
            buttons: Vec::new(),
            icon: Icon::DocumentText,
            name: shown(&name.into(), SHOWN_LINE).to_owned(),
            state: None,
            slim: false,
            dark: false,
            joined: false,
            right: 0.0,
            more: None,
            list: None,
        }
    }

    /// Keeps `width` points at the bar's right end for what the app draws over it: the title
    /// stands left of it.
    #[must_use]
    pub fn keep_right(mut self, width: f32) -> Self {
        self.right = width.max(0.0);
        self
    }

    /// A slim bar showing `title`: 32 high in white, the title in its grey from just after the
    /// window buttons' room, with no icon or state (a window view's title bar, viewer.md 「치수」
    /// 읽기용 보기 · 제목 표시줄).
    #[must_use]
    pub fn slim(look: &'a Look, window_buttons: f32, title: ScreenText) -> Self {
        TitleBar {
            slim: true,
            ..TitleBar::new(look, window_buttons, title)
        }
    }

    /// A slim bar showing `title` on the dark panel's `#191919`, its title in `#A3A3A3` (the
    /// dark view's in a window, viewer.md 「치수」 발표자 보기 · 창의 제목 표시줄).
    #[must_use]
    pub fn slim_dark(look: &'a Look, window_buttons: f32, title: ScreenText) -> Self {
        TitleBar {
            slim: true,
            dark: true,
            ..TitleBar::new(look, window_buttons, title)
        }
    }

    /// The bar's height.
    #[must_use]
    pub fn height(&self) -> f32 {
        if self.slim {
            TITLE_HEIGHT
        } else {
            TITLE_BAR_HEIGHT
        }
    }

    /// Whether it is drawn on the dark panel's colour.
    #[must_use]
    pub fn dark(&self) -> bool {
        self.dark
    }

    /// Draws no line under the bar: the part under it continues its colour (the editor's tab
    /// row, mockup `.titlebar` over `.tabrow`).
    #[must_use]
    pub fn joined(mut self) -> Self {
        self.joined = true;
        self
    }

    /// Whether the bar draws a line under it.
    #[must_use]
    pub fn lined(&self) -> bool {
        !self.dark && !self.joined
    }

    /// The bar's colour.
    #[must_use]
    pub fn fill(&self, p: &Palette) -> Color32 {
        if self.dark {
            dark::PANEL
        } else if self.slim {
            p.reading_title_fill
        } else {
            p.chrome
        }
    }

    /// Puts a narrow chevron called `name` after the button added last, which opens a list of the
    /// app's own ([`TitleBarResponse::list`]): PowerPoint's 「실행 취소」 has one. It is pressed
    /// where the button can be.
    #[must_use]
    pub fn list_beside(mut self, name: ScreenText) -> Self {
        self.list = self.buttons.len().checked_sub(1).map(|at| (at, name));
        self
    }

    /// Ends the buttons with 「…」, which opens the menu `more` (PowerPoint 16.114's 「빠른 실행
    /// 도구 모음 사용자 지정」, observed).
    #[must_use]
    pub fn more(mut self, more: TitleMore) -> Self {
        self.more = Some(more);
        self
    }

    /// Adds `button` after the window buttons' room, drawn as its icon alone.
    #[must_use]
    pub fn button(mut self, button: ToolbarCommand<A>) -> Self {
        self.buttons.push(button);
        self
    }

    /// Shows `state` after the name, in the secondary colour.
    #[must_use]
    pub fn state(mut self, state: ScreenText) -> Self {
        self.state = Some(state);
        self
    }

    /// Draws the bar over `ui`'s whole area.
    pub fn show(mut self, ui: &mut Ui) -> TitleBarResponse<A> {
        let area = ui.available_rect_before_wrap();
        // The bar itself first, so the buttons drawn over it take their own presses.
        let bar = ui.interact(
            area,
            ui.make_persistent_id("typecore-look title bar"),
            Sense::click_and_drag(),
        );
        // The bar moves and zooms the window on a drag or a double click; a press alone does
        // nothing, so its node offers assistive technology no press.
        ui.ctx()
            .accesskit_node_builder(bar.id, |node| node.remove_action(Action::Click));
        let mut answer = TitleBarResponse {
            pressed: None,
            drag_started: bar.drag_started(),
            double_clicked: bar.double_clicked(),
            toggled: None,
            list: None,
        };
        // The buttons start where PowerPoint's quick access starts in a window with the
        // system's buttons, and at the bar's left end in one without.
        let start = match self.window_buttons > 0.0 {
            true => self.window_buttons.max(TITLE_BUTTONS_LEFT),
            false => 0.0,
        };
        let mut row = ui.new_child(
            UiBuilder::new()
                .max_rect(Rect::from_min_max(
                    pos2(area.left() + start, area.top()),
                    area.max,
                ))
                .layout(Layout::left_to_right(Align::Center)),
        );
        row.spacing_mut().item_spacing.x = 0.0;
        front::fade(&mut row);
        for (at, b) in mem::take(&mut self.buttons).into_iter().enumerate() {
            let enabled = b.enabled;
            let button = match b.icon {
                Some(icon) => ToolbarButton::icon_only(self.look, icon, b.text).title_bar(),
                None => ToolbarButton::text(self.look, b.text),
            }
            .enabled(b.enabled);
            if row.add(button).clicked() {
                answer.pressed = Some(b.action);
            }
            if let Some((_, name)) = self.list.take_if(|(beside, _)| *beside == at) {
                let chevron = ToolbarButton::icon_only(self.look, Icon::ChevronDown, name)
                    .title_bar()
                    .square(TITLE_LIST)
                    .enabled(enabled);
                answer.list = Some(row.add(chevron));
            }
        }
        if let Some(more) = self.more.take() {
            answer.toggled = self.more_menu(&mut row, more);
        }
        let buttons_end = row
            .min_rect()
            .right()
            .max(area.left() + self.window_buttons);
        if self.slim {
            self.slim_title(ui, area);
        } else {
            self.title(ui, area, buttons_end + TITLE_GAP);
        }
        answer
    }

    /// The 「…」 button in `row` and its menu, which opens under the button from its left end and
    /// stays lit while open; the row pressed.
    fn more_menu(&self, row: &mut Ui, more: TitleMore) -> Option<usize> {
        let open_id = row.make_persistent_id("typecore-look title bar more open");
        let open = row.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
        let button = row.add(
            ToolbarButton::icon_only(self.look, Icon::MoreHorizontal, more.name)
                .title_bar()
                .on(open),
        );
        let mut toggled = None;
        let shown = Popup::menu(&button)
            .align(RectAlign::BOTTOM_START)
            .align_alternatives(&[])
            .gap(TITLE_MENU_GAP)
            .frame(menu_frame(MenuKind::Light, colors(row)))
            .show(|ui| {
                // Rows stand one under the next with no gap, as the mockup's menus draw them.
                ui.spacing_mut().item_spacing.y = 0.0;
                menu_heading(ui, MenuKind::Light, &more.title);
                for (i, (name, shown)) in more.rows.into_iter().enumerate() {
                    if ui
                        .add(MenuItem::new(self.look, MenuKind::Light, name).toggled(shown))
                        .clicked()
                    {
                        toggled = Some(i);
                    }
                }
            });
        let now_open = shown.is_some();
        if now_open != open {
            row.data_mut(|d| d.insert_temp(open_id, now_open));
            row.ctx().request_repaint();
        }
        toggled
    }

    /// The reading view's title, from just after the window buttons' room, cut with an
    /// ellipsis at the bar's right end, its whole text then the tooltip.
    fn slim_title(&self, ui: &Ui, area: Rect) -> Response {
        let left = area.left() + self.window_buttons + dark::TITLE_GAP;
        let room = (area.right() - left).max(0.0);
        let ink = match self.dark {
            true => dark::TEXT,
            false => colors(ui).reading_title_ink,
        };
        let galley = line_within(ui, &self.name, text::LARGE, ink, room);
        let size = galley.size();
        let cut = galley.elided;
        let at = pos2(left, area.center().y - size.y / 2.0);
        ui.painter().galley(at, galley, ink);
        let mut response = ui.interact(
            Rect::from_min_size(at, size),
            ui.make_persistent_id("typecore-look reading title"),
            Sense::hover(),
        );
        if cut {
            response = response.on_hover_text(self.name.as_str());
        }
        let label = self.name.clone();
        response.widget_info(move || WidgetInfo::labeled(Role::Label, true, label.clone()));
        response
    }

    /// The document's icon, name and state, centred on `area`, starting no further left than
    /// `left` and ending no further right than the room kept at the right end; nothing when that
    /// room holds less than the icon, an ellipsis and the state, which are never drawn over
    /// what stands beside them (the editor's command search at a phone's width).
    fn title(&self, ui: &Ui, area: Rect, left: f32) -> Option<Response> {
        let icon_side = f32::from(IconSize::S16.points());
        // The words of a window behind another are drawn faded, less than its buttons.
        let (ink, ink_2) = match front::in_front(ui.ctx()) {
            true => (colors(ui).ink, colors(ui).ink_2),
            false => (
                colors(ui).ink.gamma_multiply(behind::TITLE_OPACITY),
                colors(ui).ink_2.gamma_multiply(behind::TITLE_OPACITY),
            ),
        };
        let state = self
            .state
            .as_ref()
            .map(|s| line(ui, s, text::LARGE, FontFamily::Proportional, ink_2));
        let state_width = state.as_ref().map_or(0.0, |g| TITLE_GAP + g.size().x);
        let right = (area.right() - self.right).max(left);
        let ellipsis = line_within(ui, "…", text::LARGE, ink, f32::INFINITY)
            .size()
            .x;
        if right - left < icon_side + TITLE_GAP + ellipsis + state_width {
            return None;
        }
        let room = (right - left - icon_side - TITLE_GAP - state_width).max(0.0);
        let name_galley = line_within(ui, &self.name, text::LARGE, ink, room);
        let width = icon_side + TITLE_GAP + name_galley.size().x + state_width;
        let x = (area.center().x - width / 2.0).min(right - width).max(left);
        let rect = Rect::from_min_size(
            pos2(x, area.top()),
            vec2(width.min(right - x), area.height()),
        );
        let painter = ui.painter();
        let mid = area.center().y;
        self.look.paint_icon(
            ui,
            self.icon,
            IconSize::S16,
            pos2(x, mid - icon_side / 2.0),
            ink_2,
            true,
        );
        let mut at = x + icon_side + TITLE_GAP;
        let cut = name_galley.elided;
        let name_width = name_galley.size().x;
        painter.galley(pos2(at, mid - name_galley.size().y / 2.0), name_galley, ink);
        at += name_width + TITLE_GAP;
        if let Some(state) = state {
            painter.galley(pos2(at, mid - state.size().y / 2.0), state, ink_2);
        }
        let mut response = ui.interact(
            rect,
            ui.make_persistent_id("typecore-look title"),
            Sense::hover(),
        );
        if cut {
            response = response.on_hover_text(self.name.as_str());
        }
        let label = self.name.clone();
        response.widget_info(move || WidgetInfo::labeled(Role::Label, true, label.clone()));
        if let Some(state) = &self.state {
            describe(&response, state);
        }
        Some(response)
    }
}

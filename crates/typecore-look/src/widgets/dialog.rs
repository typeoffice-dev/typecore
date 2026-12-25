//! The dialog frame: a box over a dark backdrop, with a heading, a body and a row of buttons at
//! the bottom right, the primary one at the right end (viewer.md 「위젯」 대화상자 틀). The heading
//! and the button row stand on the panel colour and the body on the dialog's own.

use egui::text::{LayoutJob, TextFormat};
use egui::{
    Align, Align2, AreaState, Context, CornerRadius, CursorIcon, FontFamily, FontId, Frame, Id,
    Layout, Margin, Modal, Rect, RichText, Role, Sense, Stroke, Ui, UiBuilder, Vec2, Widget,
    accesskit, vec2,
};
use typecore_l10n::ScreenText;

use super::logo::paint_logo;
use super::{Button, Label, name};
use crate::Look;
use crate::fonts::bold;
use crate::form::{Form, Metrics};
use crate::icons::{Icon, IconSize};
use crate::palette::{colors, colors_of};
use crate::tokens::dialog::*;
use crate::tokens::{LINE_WIDTH, text, touch};

/// Where one of a dialog's buttons stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonPlace {
    /// In the button row, from its right end.
    #[default]
    End,
    /// At the button row's left end, apart from the ones that answer the dialog.
    Start,
    /// In the heading before the title, as a link to the page the dialog's page is one level
    /// below, an arrow between the two. An alert has no heading and draws none.
    Heading,
}

/// One button of a dialog.
#[derive(Clone, Debug)]
pub struct DialogButton {
    /// Its text.
    pub text: ScreenText,
    /// Whether it is the primary button, drawn at the row's right end in the accent colour.
    pub primary: bool,
    /// Whether it can be pressed.
    pub enabled: bool,
    /// The icon before its text, in the button row.
    pub icon: Option<Icon>,
    /// Where it stands.
    pub place: ButtonPlace,
}

impl DialogButton {
    /// The primary button `text`.
    #[must_use]
    pub fn primary(text: ScreenText) -> Self {
        DialogButton {
            text,
            primary: true,
            enabled: true,
            icon: None,
            place: ButtonPlace::End,
        }
    }

    /// A secondary button `text`.
    #[must_use]
    pub fn secondary(text: ScreenText) -> Self {
        DialogButton {
            primary: false,
            ..DialogButton::primary(text)
        }
    }

    /// Whether the button can be pressed.
    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Draws `icon` before the text.
    #[must_use]
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Stands the button at `place`.
    #[must_use]
    pub fn at(mut self, place: ButtonPlace) -> Self {
        self.place = place;
        self
    }
}

/// What a dialog's user did this frame.
#[derive(Debug)]
pub struct DialogResponse<R> {
    /// What the body returned.
    pub inner: R,
    /// The button pressed, by its index among the buttons given.
    pub pressed: Option<usize>,
    /// Whether the user asked to close it (Esc, or a press on the backdrop).
    pub dismissed: bool,
}

/// The size a dialog is measured at in the product it follows, in points: its box's width and,
/// for a dialog whose list fills what its other parts leave, its height. A dialog takes its
/// measured size; [`DialogKind`]'s width stands only for a dialog that has none.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DialogSize {
    /// The box's width.
    pub width: f32,
    /// The box's height; `None` when the box is as high as what it holds.
    pub height: Option<f32>,
}

/// What a dialog is, which sets its width when it has no measured [`DialogSize`] (viewer.md
/// 「PDF로 내보내기」, mockup `.dlg`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DialogKind {
    /// A dialog of its own: [`DIALOG_WIDTH`].
    #[default]
    Standard,
    /// 「PDF로 내보내기」: [`EXPORT_WIDTH`].
    Export,
    /// A question before an action, as 「같은 이름의 파일이 있습니다」: [`QUESTION_WIDTH`].
    Question,
    /// An alert: a message with no heading, its title drawn bold at the left as the body's text
    /// above the body and the buttons, which share the box's width, the primary one (added
    /// last) at the right (「재구성한 쇼를 같은 이름으로 2개 만들 수 없습니다」; viewer.md
    /// 「대화상자 치수」 알림): [`ALERT_WIDTH`].
    Alert,
    /// A dialog about the page behind it, which stays in sight: at the window's left, [`BESIDE_LEFT`]
    /// in from its edge, [`DIALOG_WIDTH`] wide.
    Beside,
}

impl DialogKind {
    /// The width of a dialog of this kind.
    #[must_use]
    pub fn width(self) -> f32 {
        match self {
            DialogKind::Standard | DialogKind::Beside => DIALOG_WIDTH,
            DialogKind::Export => EXPORT_WIDTH,
            DialogKind::Question => QUESTION_WIDTH,
            DialogKind::Alert => ALERT_WIDTH,
        }
    }
}

/// A modal dialog titled `title`, as large as its measured [`DialogSize`], else as wide as its
/// [`DialogKind`] makes it.
#[derive(Debug)]
pub struct Dialog<'a> {
    look: &'a Look,
    id: Id,
    title: ScreenText,
    kind: DialogKind,
    size: Option<DialogSize>,
    buttons: Vec<DialogButton>,
}

impl<'a> Dialog<'a> {
    /// The dialog `id` titled `title`, with no buttons yet.
    #[must_use]
    pub fn new(look: &'a Look, id: Id, title: ScreenText) -> Self {
        Dialog {
            look,
            id,
            title,
            kind: DialogKind::Standard,
            size: None,
            buttons: Vec::new(),
        }
    }

    /// Makes the dialog one of `kind`, as wide as that kind is unless it has a measured size.
    #[must_use]
    pub fn kind(mut self, kind: DialogKind) -> Self {
        self.kind = kind;
        self
    }

    /// Gives the dialog its measured `size`.
    #[must_use]
    pub fn size(mut self, size: DialogSize) -> Self {
        self.size = Some(size);
        self
    }

    /// Adds `button`; the buttons stand in the order added, so the primary one is added last.
    #[must_use]
    pub fn button(mut self, button: DialogButton) -> Self {
        self.buttons.push(button);
        self
    }

    /// Draws the dialog over everything in `ctx`, its body drawn by `body`. Its width is its
    /// measured width, else its kind's, or the window's less [`touch::MARGIN`] on each side,
    /// whichever is smaller. A measured height is kept the same way, the buttons standing at the
    /// box's bottom and the body given what the heading and the buttons leave, which a list in
    /// it fills ([`Ui::available_height`]). An alert keeps [`ALERT_MESSAGE_MARGIN`] around its
    /// message and [`ALERT_FOOTER_MARGIN`] around its buttons at the pointer sizes, so with no
    /// measured height it is as high as PowerPoint draws an alert of as many lines. In the narrow layout its buttons stand across it one
    /// under another, the primary one on top, and the box is as high as what it holds; on a
    /// phone it is a sheet along the window's bottom, as wide as the window, which a question
    /// closes by its buttons alone (viewer.md 「너비 등급과 터치 배치」 대화상자, 「휴대폰 등급」
    /// 대화상자).
    pub fn show<R>(self, ctx: &Context, body: impl FnOnce(&mut Ui) -> R) -> DialogResponse<R> {
        let p = colors_of(ctx);
        let form = Form::get(ctx);
        let screen = ctx.content_rect();
        let sheet = form.phone;
        let width = match sheet {
            true => screen.width(),
            false => self
                .size
                .map_or(self.kind.width(), |s| s.width)
                .min(screen.width() - 2.0 * touch::MARGIN),
        };
        let stacked = form.narrow();
        let height = match sheet || stacked {
            true => None,
            false => self
                .size
                .and_then(|s| s.height)
                .map(|h| h.min(screen.height() - 2.0 * touch::MARGIN)),
        };
        let radius = match sheet {
            true => CornerRadius {
                nw: touch::SHEET_RADIUS,
                ne: touch::SHEET_RADIUS,
                sw: 0,
                se: 0,
            },
            false => CornerRadius::same(RADIUS),
        };
        let frame = Frame::new()
            .fill(p.dialog)
            .corner_radius(radius)
            .shadow(SHADOW)
            .inner_margin(Margin::ZERO);
        // Screen readers and the accessibility tree read the box as a dialog named by its title,
        // holding its heading, its body and its buttons.
        let mut area = Modal::default_area(self.id).accessible_name(self.title.as_str());
        if sheet {
            area = area.anchor(Align2::CENTER_BOTTOM, Vec2::ZERO);
        } else {
            let offset = whole_point_offset(ctx, self.id, screen);
            area = match self.kind {
                DialogKind::Beside => area.anchor(Align2::LEFT_CENTER, vec2(BESIDE_LEFT, offset.y)),
                _ => area.anchor(Align2::CENTER_CENTER, offset),
            };
        }
        let modal = Modal::new(self.id)
            .area(area)
            .backdrop_color(BACKDROP)
            .frame(frame);
        let mut pressed = None;
        let look = self.look;
        let buttons = &self.buttons;
        let modal = modal.show(ctx, |ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = 0.0;
            if sheet {
                let (rect, _) = ui
                    .allocate_exact_size(vec2(width, touch::SHEET_HANDLE.y * 3.0), Sense::hover());
                ui.painter().rect_filled(
                    Rect::from_center_size(rect.center(), touch::SHEET_HANDLE),
                    CornerRadius::same((touch::SHEET_HANDLE.y / 2.0) as u8),
                    p.ink_3,
                );
            }
            // An alert has no heading or separators: its title is the body's first text, bold,
            // and at the pointer sizes its message and its buttons stand at the alert's own
            // places (viewer.md 「대화상자 치수」 알림).
            let alert = self.kind == DialogKind::Alert;
            let icon = look.app_icon();
            let chrome = match (alert, form.touch()) {
                (true, false) => Chrome::Alert {
                    icon: icon.is_some(),
                },
                (_, true) => Chrome::Touch,
                (false, false) => Chrome::Pointer,
            };
            // The app's own icon stands above an alert's message, where PowerPoint's alerts
            // draw theirs; with no icon the message starts at the top and no band is left.
            if let (Chrome::Alert { icon: true }, Some(svg)) = (chrome, icon) {
                let at = ui.max_rect().min + Vec2::splat(ALERT_ICON_AT);
                paint_logo(ui, svg, Rect::from_min_size(at, Vec2::splat(ALERT_ICON)));
            }
            let title = &self.title;
            let body = |ui: &mut Ui| {
                if alert {
                    ui.add(
                        Label::new(title.clone())
                            .bold()
                            .size(text::DIALOG_TITLE)
                            .line_height(ALERT_LINE_HEIGHT)
                            .wrap(),
                    );
                }
                body(ui)
            };
            let line = |ui: &mut Ui| {
                if !alert {
                    separator(ui);
                }
            };
            if !alert {
                let touch = form.touch();
                let margin = match touch {
                    true => TOUCH_HEADING_MARGIN,
                    false => HEADING_MARGIN,
                };
                // At the pointer sizes the heading is HEADING_HEIGHT high, its title in the
                // middle; at the touch sizes it is as high as its title and its margin.
                let height = match touch {
                    true => 0.0,
                    false => HEADING_HEIGHT,
                };
                // Under a sheet's handle the heading's corners are square.
                let corners = match sheet {
                    true => CornerRadius::ZERO,
                    false => CornerRadius {
                        sw: 0,
                        se: 0,
                        ..radius
                    },
                };
                let band = Frame::new().fill(p.panel).corner_radius(corners);
                band.inner_margin(margin).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.allocate_ui_with_layout(
                        vec2(ui.available_width(), height),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.set_min_height(height);
                            for (index, b) in placed(buttons, ButtonPlace::Heading) {
                                if heading_link(ui, look, b) {
                                    pressed = Some(index);
                                }
                            }
                            ui.label(
                                RichText::new(title.as_str())
                                    .size(text::DIALOG_TITLE)
                                    .family(bold())
                                    .color(p.ink),
                            );
                        },
                    );
                });
                separator(ui);
            }
            ui.ctx()
                .data_mut(|d| d.insert_temp(fills_id(), height.is_some()));
            let Some(height) = height else {
                let above = ui.min_rect().height();
                let inner = body_frame(ui, chrome, body);
                let held = ui.min_rect().height() - above - chrome.body_margin().sum().y;
                line(ui);
                pressed = footer(ui, look, buttons, stacked, (chrome, radius)).or(pressed);
                // What the box holds beside the body's own height, which [`body_room`] reads in
                // the frame after.
                let beside = ui.min_rect().height() - held;
                ui.ctx()
                    .data_mut(|d| d.insert_temp(beside_body_id(), beside));
                return inner;
            };
            // The body takes what the heading and the buttons leave, the buttons' height read
            // from the frame before (none on the first), so the buttons stand at the box's
            // bottom whatever the body holds; what it holds past that height is cut off.
            let footer_id = self.id.with("footer height");
            let footer_height = ui
                .ctx()
                .data(|d| d.get_temp::<f32>(footer_id))
                .unwrap_or(0.0);
            let separator_height = match alert {
                true => 0.0,
                false => 1.0,
            };
            let body_height =
                (height - ui.min_rect().height() - footer_height - separator_height).max(0.0);
            let area = Rect::from_min_size(ui.cursor().min, vec2(width, body_height));
            let inner = ui
                .scope_builder(UiBuilder::new().max_rect(area), |ui| {
                    ui.set_clip_rect(area.intersect(ui.clip_rect()));
                    ui.set_min_height(body_height);
                    body_frame(ui, chrome, body)
                })
                .inner;
            line(ui);
            let top = ui.cursor().min.y;
            pressed = footer(ui, look, buttons, stacked, (chrome, radius)).or(pressed);
            let drawn = ui.min_rect().bottom() - top;
            ui.ctx().data_mut(|d| d.insert_temp(footer_id, drawn));
            inner
        });
        // The dialog's node is the modal area's (its id is the dialog's); the area gives it no
        // extent of its own, so it takes the box's.
        let rect = modal.response.rect;
        ctx.accesskit_node_builder(self.id, |node| {
            node.set_bounds(accesskit::Rect {
                x0: rect.min.x.into(),
                y0: rect.min.y.into(),
                x1: rect.max.x.into(),
                y1: rect.max.y.into(),
            });
        });
        // On a touch screen a question closes by its buttons alone, as a dialog or as a sheet
        // (mockup 「뷰어 태블릿 · 대화상자 · 좁은 폭」, 「뷰어 휴대폰 · 대화상자 시트」).
        let asks = form.touch() && self.kind == DialogKind::Question;
        DialogResponse {
            dismissed: modal.should_close() && !(asks && modal.backdrop_response.clicked()),
            inner: modal.inner,
            pressed,
        }
    }
}

/// Where the dialog drawn this frame keeps whether its body has a measured height to fill.
fn fills_id() -> Id {
    Id::unique("typecore-look dialog body fills")
}

/// The height a list in a dialog's body takes: what the body has left with `below` points kept
/// under the list, never less than `least`, when the dialog has a measured height; `otherwise`
/// when the dialog is as high as what it holds (no measured height, the narrow layout, a
/// phone's sheet).
#[must_use]
pub fn list_height(ui: &Ui, below: f32, least: f32, otherwise: f32) -> f32 {
    let fills = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(fills_id()))
        .unwrap_or(false);
    match fills {
        true => (ui.available_height() - below).max(least),
        false => otherwise,
    }
}

/// Where the dialog drawn this frame keeps what its box holds beside its body's own height.
fn beside_body_id() -> Id {
    Id::unique("typecore-look dialog beside its body")
}

/// The most height the body of a dialog that is as high as what it holds can take in the window:
/// what the heading, the buttons and the body's margin leave of it, [`touch::MARGIN`] kept over
/// and under the box. A body that can be taller scrolls in it ([`scrolled_past`]).
///
/// [`scrolled_past`]: super::scrolled_past
#[must_use]
pub fn body_room(ui: &Ui) -> f32 {
    let beside = ui
        .ctx()
        .data(|d| d.get_temp::<f32>(beside_body_id()))
        .unwrap_or(0.0);
    (ui.ctx().content_rect().height() - 2.0 * touch::MARGIN - beside).max(0.0)
}

/// Which spaces a dialog's frame keeps: a dialog's at the pointer sizes, an alert's at the
/// pointer sizes (with the app's icon above its message, or none), or the touch sizes' own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Chrome {
    Pointer,
    Alert { icon: bool },
    Touch,
}

impl Chrome {
    /// The space around the body.
    fn body_margin(self) -> Margin {
        match self {
            Chrome::Pointer => BODY_MARGIN,
            Chrome::Alert { icon: true } => ALERT_MESSAGE_MARGIN,
            Chrome::Alert { icon: false } => Margin {
                top: ALERT_MESSAGE_TOP_WITHOUT_ICON,
                ..ALERT_MESSAGE_MARGIN
            },
            Chrome::Touch => TOUCH_BODY_MARGIN,
        }
    }
}

/// The body's frame: its margin, and its parts [`BODY_GAP`] apart.
fn body_frame<R>(ui: &mut Ui, chrome: Chrome, body: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .inner_margin(chrome.body_margin())
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = BODY_GAP;
            body(ui)
        })
        .inner
}

/// The buttons standing at `place`, each with its index among all of them.
fn placed(
    buttons: &[DialogButton],
    place: ButtonPlace,
) -> impl Iterator<Item = (usize, &DialogButton)> {
    buttons
        .iter()
        .enumerate()
        .filter(move |(_, b)| b.place == place)
}

/// The link `b` before the title and the arrow after it ([`ButtonPlace::Heading`]); whether it
/// was pressed. At the touch sizes the link takes a press over the touch target's height.
fn heading_link(ui: &mut Ui, look: &Look, b: &DialogButton) -> bool {
    let p = colors(ui);
    ui.spacing_mut().item_spacing.x = HEADING_LINK_GAP;
    let ink = match b.enabled {
        true => p.link,
        false => p.ink_3,
    };
    let font = FontId::new(text::DIALOG_TITLE, FontFamily::Proportional);
    let mut job = LayoutJob::default();
    job.append(
        b.text.as_str(),
        0.0,
        TextFormat {
            underline: Stroke::new(LINE_WIDTH, ink),
            ..TextFormat::simple(font, ink)
        },
    );
    let galley = ui.painter().layout_job(job);
    let (rect, drawn) = ui.allocate_exact_size(galley.size(), Sense::hover());
    let taller = (Metrics::of(ui).min_target - rect.height()).max(0.0) / 2.0;
    let sense = match b.enabled {
        true => Sense::click(),
        false => Sense::hover(),
    };
    let response = ui
        .interact(
            rect.expand2(vec2(0.0, taller)),
            drawn.id.with("heading link"),
            sense,
        )
        .on_hover_cursor(CursorIcon::PointingHand);
    ui.painter().galley(rect.min, galley, ink);
    let arrow = f32::from(IconSize::S12.points());
    let (at, _) = ui.allocate_exact_size(vec2(arrow, arrow), Sense::hover());
    look.paint_icon(ui, Icon::ChevronRight, IconSize::S12, at.min, p.ink_3, true);
    name(&response, Role::Link, b.enabled, &b.text);
    response.clicked()
}

/// The row of `buttons`, from the right in one row with the ones of [`ButtonPlace::Start`] at
/// its left end, across an alert's width in equal parts in the order added, or across the box
/// one under another with the primary one (added last) on top when `stacked`; answers the index
/// of the one pressed. A heading's link is no part of the row. A dialog's row stands on the panel
/// colour in the lower corners of the box's `radius`, an alert's on the alert's own.
fn footer(
    ui: &mut Ui,
    look: &Look,
    buttons: &[DialogButton],
    stacked: bool,
    (chrome, radius): (Chrome, CornerRadius),
) -> Option<usize> {
    let mut pressed = None;
    let (margin, gap) = match chrome {
        Chrome::Pointer => (FOOTER_MARGIN, FOOTER_BUTTON_GAP),
        Chrome::Alert { .. } => (ALERT_FOOTER_MARGIN, ALERT_BUTTON_GAP),
        Chrome::Touch => (TOUCH_FOOTER_MARGIN, TOUCH_FOOTER_BUTTON_GAP),
    };
    let band = match chrome {
        Chrome::Alert { .. } => Frame::new(),
        Chrome::Pointer | Chrome::Touch => {
            Frame::new()
                .fill(colors(ui).panel)
                .corner_radius(CornerRadius {
                    nw: 0,
                    ne: 0,
                    ..radius
                })
        }
    };
    band.inner_margin(margin).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let mut add = |ui: &mut Ui, index: usize, b: &DialogButton| {
            let widget = if b.primary {
                Button::primary(look, b.text.clone())
            } else {
                Button::secondary(look, b.text.clone())
            };
            let widget = match chrome {
                Chrome::Alert { .. } => widget.in_alert(),
                Chrome::Pointer | Chrome::Touch => widget.in_dialog(),
            };
            let widget = match b.icon {
                Some(icon) => widget.icon(icon),
                None => widget,
            };
            if widget.enabled(b.enabled).ui(ui).clicked() {
                pressed = Some(index);
            }
        };
        let row: Vec<(usize, &DialogButton)> = buttons
            .iter()
            .enumerate()
            .filter(|(_, b)| b.place != ButtonPlace::Heading)
            .collect();
        let starts = row.iter().any(|(_, b)| b.place == ButtonPlace::Start);
        match (stacked, chrome) {
            // Each button in a column of its part of the row, laid out justified so the button
            // is as wide as its part.
            (false, Chrome::Alert { .. }) => {
                let count = row.len().max(1) as f32;
                let part = (ui.available_width() - gap * (count - 1.0)) / count;
                let across = vec2(ui.available_width(), 0.0);
                ui.allocate_ui_with_layout(across, Layout::left_to_right(Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for &(index, b) in &row {
                        ui.allocate_ui_with_layout(
                            vec2(part, 0.0),
                            Layout::top_down_justified(Align::Center),
                            |ui| {
                                ui.set_width(part);
                                add(ui, index, b);
                            },
                        );
                    }
                });
            }
            (true, _) => {
                ui.with_layout(Layout::top_down_justified(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.y = BUTTON_GAP;
                    for &(index, b) in row.iter().rev() {
                        add(ui, index, b);
                    }
                });
            }
            // The start's buttons from the left and the rest of the row from the right, on one
            // line as tall as its buttons.
            (false, _) if starts => {
                let across = vec2(ui.available_width(), 0.0);
                ui.allocate_ui_with_layout(across, Layout::left_to_right(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for &(index, b) in &row {
                        if b.place == ButtonPlace::Start {
                            add(ui, index, b);
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for &(index, b) in row.iter().rev() {
                            if b.place == ButtonPlace::End {
                                add(ui, index, b);
                            }
                        }
                    });
                });
            }
            // One row from the right, as tall as its buttons: a layout given the rest of the
            // box would stretch the row to every height it is offered.
            (false, _) => {
                ui.allocate_ui_with_layout(
                    vec2(ui.available_width(), 0.0),
                    Layout::right_to_left(Align::Center).with_main_wrap(true),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for &(index, b) in row.iter().rev() {
                            add(ui, index, b);
                        }
                    },
                );
            }
        }
    });
    pressed
}

/// A line across the box, one point high, where the layout stands next.
fn separator(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(
        rect.x_range(),
        rect.top() + 0.5,
        Stroke::new(LINE_WIDTH, colors(ui).line_soft),
    );
}

/// How far a box centred in `screen` moves for its top left corner to stand on whole points,
/// read from the size it had last frame (none the first): the position of a centred box of an
/// odd size is half a point, which one pixel a point rounds one way and two pixels a point
/// another, so its contents would stand half a point apart on the two screens.
fn whole_point_offset(ctx: &Context, id: Id, screen: Rect) -> Vec2 {
    let Some(size) = AreaState::load(ctx, id).and_then(|s| s.size) else {
        return Vec2::ZERO;
    };
    let at = screen.center() - size / 2.0;
    vec2(at.x.round() - at.x, at.y.round() - at.y)
}

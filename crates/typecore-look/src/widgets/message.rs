//! The message bar laid over the top of the page area: information, a warning or an error,
//! one at a time (viewer.md 「창 구성」 메시지 막대, 「색」).

use egui::emath::GuiRounding;
use egui::text::{LayoutJob, TextFormat};
use egui::{
    CornerRadius, CursorIcon, FontFamily, FontId, Pos2, Rect, Response, Role, Sense, Shape, Stroke,
    Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};
use typecore_l10n::{Args, Localizer, ScreenText};

use super::{Button, name};
use crate::Look;
use crate::fonts::bold;
use crate::form::{Form, Metrics};
use crate::icons::{Icon, IconSize};
use crate::keys;
use crate::palette::{MessageColors, Palette, colors};
use crate::tokens::message::{self, *};
use crate::tokens::touch;
use crate::tokens::{LINE_WIDTH, text};

/// What a message bar says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageKind {
    /// Information, with `info`.
    Info,
    /// A warning, with `warning`.
    Warning,
    /// An error, with `error_circle`.
    Error,
}

impl MessageKind {
    /// Its colours.
    #[must_use]
    pub fn colors(self, p: &Palette) -> MessageColors {
        match self {
            MessageKind::Info => p.message_info,
            MessageKind::Warning => p.message_warning,
            MessageKind::Error => p.message_error,
        }
    }

    /// Its icon.
    #[must_use]
    pub fn icon(self) -> Icon {
        match self {
            MessageKind::Info => Icon::Info,
            MessageKind::Warning => Icon::Warning,
            MessageKind::Error => Icon::ErrorCircle,
        }
    }
}

/// The steps of each rounded corner's arc.
const CORNER_STEPS: u16 = 16;

/// The outline of a bar standing in `bar`, clockwise: its top corners square and its bottom
/// corners circular arcs of [`message::CORNER_RADIUS`]. The arcs are drawn as a path because a
/// rounded rectangle's radius cannot pass half the rectangle's height, and the bar's corners
/// reach more than half of its 28 points. The arcs' points come from the circle's rational
/// form, the same on every target.
fn outline(bar: Rect) -> Vec<Pos2> {
    let radius = message::CORNER_RADIUS
        .min(bar.width() / 2.0)
        .min(bar.height());
    let right = pos2(bar.right() - radius, bar.bottom() - radius);
    let left = pos2(bar.left() + radius, bar.bottom() - radius);
    let mut points = vec![bar.left_top(), bar.right_top()];
    // From the right edge down to the bottom edge, then from the bottom edge up to the left.
    points.extend((0..=CORNER_STEPS).map(|step| right + radius * arc(step)));
    points.extend((0..=CORNER_STEPS).map(|step| {
        let point = arc(step);
        left + radius * vec2(-point.y, point.x)
    }));
    points
}

/// The point `step` of [`CORNER_STEPS`] along a quarter of the unit circle, from (1, 0) to
/// (0, 1).
fn arc(step: u16) -> Vec2 {
    let t = f32::from(step) / f32::from(CORNER_STEPS);
    let d = 1.0 + t * t;
    vec2((1.0 - t * t) / d, 2.0 * t / d)
}

/// What a message bar's user did this frame.
#[derive(Debug)]
pub struct MessageBarResponse {
    /// The whole bar.
    pub response: Response,
    /// The button pressed, by its index among the bar's buttons.
    pub action: Option<usize>,
    /// Whether the close button was pressed.
    pub closed: bool,
    /// Whether the bar itself was pressed, outside its buttons ([`MessageBar::pressable`]).
    pub pressed: bool,
}

/// A message bar as wide as the place it is drawn in: a 16 point icon, its text in 12.5
/// points (after its lead in bold, where it has one), its buttons, each with its icon where it
/// has one, and, when it can be closed, a close button.
#[derive(Debug)]
pub struct MessageBar<'a> {
    look: &'a Look,
    l10n: &'a Localizer,
    kind: MessageKind,
    lead: Option<ScreenText>,
    text: ScreenText,
    actions: Vec<(ScreenText, bool, Option<Icon>)>,
    closable: bool,
    icon: Option<Icon>,
    progress: Option<f32>,
    pressable: bool,
}

impl<'a> MessageBar<'a> {
    /// The bar of `kind` saying `text`; `l10n` names its close button.
    #[must_use]
    pub fn new(look: &'a Look, l10n: &'a Localizer, kind: MessageKind, text: ScreenText) -> Self {
        MessageBar {
            look,
            l10n,
            kind,
            lead: None,
            text,
            actions: Vec::new(),
            closable: false,
            icon: None,
            progress: None,
            pressable: false,
        }
    }

    /// Draws `icon` in place of the kind's, as 「글꼴 받기 확인」 draws `text_font` (viewer.md
    /// 「글꼴」).
    #[must_use]
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Draws a progress bar after the text, filled to `done` (0 to 1) of its width, as
    /// 「글꼴 받는 중」 does ([`message::PROGRESS_WIDTH`]).
    #[must_use]
    pub fn progress(mut self, done: f32) -> Self {
        self.progress = Some(done.clamp(0.0, 1.0));
        self
    }

    /// Puts `lead` in bold before the text, the look's separator between them, as the write
    /// lock's 「읽기 전용 · …」 (viewer.md 「창 구성」 메시지 막대). Screen readers read the lead,
    /// the separator and the text as one name.
    #[must_use]
    pub fn lead(mut self, lead: ScreenText) -> Self {
        self.lead = Some(lead);
        self
    }

    /// Adds the secondary button `text` after the ones added before.
    #[must_use]
    pub fn action(mut self, text: ScreenText) -> Self {
        self.actions.push((text, false, None));
        self
    }

    /// Adds the secondary button `text` with `icon` before its name, after the ones added
    /// before, as 「다시 시도」 and 「복제본으로 편집」 are.
    #[must_use]
    pub fn action_with_icon(mut self, text: ScreenText, icon: Icon) -> Self {
        self.actions.push((text, false, Some(icon)));
        self
    }

    /// Adds the primary button `text` after the ones added before, as 「받기」 is (viewer.md
    /// 「글꼴」).
    #[must_use]
    pub fn primary_action(mut self, text: ScreenText) -> Self {
        self.actions.push((text, true, None));
        self
    }

    /// Gives the bar a close button.
    #[must_use]
    pub fn closable(mut self) -> Self {
        self.closable = true;
        self
    }

    /// Makes the bar itself a button, named by its sentence: a press on it outside its buttons
    /// is answered as [`MessageBarResponse::pressed`], and the hand pointer stands over it. The
    /// bar of a long job opens the job's page this way.
    #[must_use]
    pub fn pressable(mut self) -> Self {
        self.pressable = true;
        self
    }

    /// Draws the bar at the top of `ui`'s space, as wide as it. At the touch sizes it is at
    /// least [`touch::BAR`] high, its text 13 points and its close button a 44 point target; in
    /// the narrow layout its text wraps across the bar, its buttons stand on the line under the
    /// text and its close button at the top right (viewer.md 「너비 등급과 터치 배치」 메시지 막대).
    pub fn show(self, ui: &mut Ui) -> MessageBarResponse {
        let palette = colors(ui);
        let colors = self.kind.colors(palette);
        let m = Metrics::of(ui);
        let narrow = Form::get(ui.ctx()).narrow();
        let (size, padding) = match m.touch() {
            true => (touch::TEXT, TOUCH_PADDING),
            false => (text::BODY, (PADDING.0, PADDING.0, PADDING.1)),
        };
        let font = FontId::new(size, FontFamily::Proportional);
        let icon_side = f32::from(IconSize::S16.points());
        let close_icon = f32::from(IconSize::S12.points());
        let close_side = close_icon.max(m.min_target);
        let top = ui.cursor().min;
        let width = ui.available_width();
        let buttons: Vec<Button<'_>> = self
            .actions
            .iter()
            .map(|(t, primary, icon)| {
                let button = if *primary {
                    Button::primary(self.look, t.clone())
                } else {
                    Button::secondary(self.look, t.clone())
                }
                .in_bar();
                match icon {
                    Some(icon) => button.icon(*icon),
                    None => button,
                }
            })
            .collect();
        let sizes: Vec<Vec2> = buttons.iter().map(|b| b.size(ui)).collect();
        let close_width = if self.closable { close_side + GAP } else { 0.0 };
        let buttons_width: f32 = sizes.iter().map(|s| s.x + GAP).sum();
        let text_left = padding.0 + icon_side + GAP;
        // Narrow, the buttons go under the text and only the close button shares its line.
        let right_width = match narrow {
            true => close_width,
            false => buttons_width + close_width,
        };
        let progress_width = match self.progress {
            Some(_) => message::PROGRESS_GAP + message::PROGRESS_WIDTH,
            None => 0.0,
        };
        let text_width = (width - padding.1 - right_width - text_left - progress_width).max(0.0);
        let lead = self.lead.as_ref().map(|lead| {
            self.l10n.text_with(
                keys::LOOK_MESSAGE_LEAD,
                &Args::new().text("lead", lead.as_str()),
            )
        });
        let mut job = LayoutJob::default();
        job.wrap.max_width = text_width;
        if let Some(lead) = &lead {
            // The space between the separator and the sentence is the lead's, in bold.
            job.append(
                &format!("{} ", lead.as_str()),
                0.0,
                TextFormat::simple(FontId::new(size, bold()), colors.text),
            );
        }
        job.append(
            self.text.as_str(),
            0.0,
            TextFormat::simple(font, colors.text),
        );
        let galley = ui.painter().layout_job(job);
        let tallest = sizes.iter().map(|s| s.y).fold(0.0, f32::max);
        let first = match narrow {
            true => galley
                .size()
                .y
                .max(icon_side)
                .max(close_side * f32::from(self.closable)),
            false => tallest.max(galley.size().y).max(icon_side),
        };
        let second = match narrow && !sizes.is_empty() {
            true => tallest + padding.2,
            false => 0.0,
        };
        // The padding holds the content under the bar's top line, as `.msgbar` does: a 20
        // point button makes the bar 28 points high, the height it keeps with no button. The
        // bar stands on whole points, so what the window lays out under it does too.
        let height = (first + second + padding.2 * 2.0 + LINE_WIDTH)
            .max(m.message_min)
            .round();
        let bar = Rect::from_min_size(top, vec2(width, height));
        let sense = match self.pressable {
            true => Sense::click(),
            false => Sense::hover(),
        };
        let mut response = ui.allocate_rect(bar, sense);
        if self.pressable {
            response = response.on_hover_cursor(CursorIcon::PointingHand);
        }
        // The buttons take their ids from the bar's own, not from the widgets counted before it:
        // a press whose release comes after those widgets changed still lands.
        let scope = ui.scope_id().with(("message bar", self.text.as_str()));
        let mut inner = ui.new_child(UiBuilder::new().scope_id(scope).max_rect(bar));
        // On whole pixels, as a filled rectangle is, so the straight edges stay sharp.
        let shape = bar.round_to_pixels(ui.ctx().pixels_per_point());
        ui.painter().add(Shape::convex_polygon(
            outline(shape),
            colors.fill,
            Stroke::NONE,
        ));
        ui.painter().hline(
            bar.x_range(),
            bar.top() + 0.5,
            Stroke::new(LINE_WIDTH, colors.border),
        );
        let content_top = bar.top() + LINE_WIDTH;
        let middle = match narrow {
            true => content_top + padding.2 + first / 2.0,
            false => content_top + (bar.height() - LINE_WIDTH) / 2.0,
        };
        self.look.paint_icon(
            ui,
            self.icon.unwrap_or_else(|| self.kind.icon()),
            IconSize::S16,
            pos2(bar.left() + padding.0, middle - icon_side / 2.0),
            colors.icon,
            true,
        );
        let text_right = bar.left() + text_left + galley.size().x;
        ui.painter().galley(
            pos2(bar.left() + text_left, middle - galley.size().y / 2.0),
            galley,
            colors.text,
        );
        if let Some(done) = self.progress {
            let track = Rect::from_min_size(
                pos2(
                    text_right + message::PROGRESS_GAP,
                    middle - message::PROGRESS_HEIGHT / 2.0,
                ),
                vec2(message::PROGRESS_WIDTH, message::PROGRESS_HEIGHT),
            );
            let radius = CornerRadius::same(message::PROGRESS_RADIUS);
            ui.painter()
                .rect_filled(track, radius, palette.progress_track);
            let filled = Rect::from_min_size(track.min, vec2(track.width() * done, track.height()));
            ui.painter().rect_filled(filled, radius, palette.select);
        }
        let (mut x, row_middle) = match narrow {
            true => (
                bar.left() + text_left,
                content_top + padding.2 + first + padding.2 + tallest / 2.0,
            ),
            false => (bar.right() - padding.1 - right_width + GAP, middle),
        };
        let mut action = None;
        for (index, (button, size)) in buttons.into_iter().zip(sizes).enumerate() {
            let rect = Rect::from_min_size(pos2(x, row_middle - size.y / 2.0), size);
            if inner.put(rect, button).clicked() {
                action = Some(index);
            }
            x += size.x + GAP;
        }
        let mut closed = false;
        if self.closable {
            let left = match narrow {
                true => bar.right() - padding.1 - close_side,
                false => x,
            };
            let rect = Rect::from_min_size(
                pos2(left, middle - close_side / 2.0),
                vec2(close_side, close_side),
            );
            let close_name = self.l10n.text(keys::LOOK_MESSAGE_CLOSE);
            let close = inner
                .interact(rect, scope.with("close"), Sense::click())
                .on_hover_text(close_name.as_str());
            self.look.paint_icon(
                ui,
                Icon::Dismiss,
                IconSize::S12,
                rect.center() - vec2(close_icon, close_icon) / 2.0,
                colors.text,
                true,
            );
            name(&close, Role::Button, true, &close_name);
            closed = close.clicked();
        }
        let role = match self.pressable {
            true => Role::Button,
            false => Role::Label,
        };
        match &lead {
            Some(lead) => {
                let label = format!("{} {}", lead.as_str(), self.text.as_str());
                response.widget_info(move || WidgetInfo::labeled(role, true, label.clone()));
            }
            None => name(&response, role, true, &self.text),
        }
        MessageBarResponse {
            pressed: self.pressable && response.clicked(),
            response,
            action,
            closed,
        }
    }
}

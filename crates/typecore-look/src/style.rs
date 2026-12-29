//! The egui `Style` and `Visuals` made from the tokens, one for each theme: [`style`] makes the
//! style of a theme in its palette and [`Look`](crate::Look) makes both once.

use egui::style::{ScrollStyle, Selection, WidgetVisuals, Widgets};
use egui::{
    Color32, Context, CornerRadius, FontFamily, FontId, Stroke, Style, TextStyle, Theme,
    ThemePreference, Visuals,
};

use crate::fonts::bold;
use crate::palette::Palette;
use crate::tokens::{LINE_WIDTH, SELECTION_OPACITY, button, popover, scroll, text};

/// The egui style of the look in `theme`: text sizes, widget colours and the visuals of
/// [`visuals`].
#[must_use]
pub fn style(theme: Theme) -> Style {
    let mut style = Style {
        visuals: visuals(theme),
        ..Style::default()
    };
    style.text_styles = [
        (TextStyle::Heading, FontId::new(text::PAGE_TITLE, bold())),
        (
            TextStyle::Body,
            FontId::new(text::BODY, FontFamily::Proportional),
        ),
        (
            TextStyle::Button,
            FontId::new(text::BODY, FontFamily::Proportional),
        ),
        (
            TextStyle::Small,
            FontId::new(text::STATUS, FontFamily::Proportional),
        ),
        (
            TextStyle::Monospace,
            FontId::new(text::BODY, FontFamily::Monospace),
        ),
    ]
    .into();
    style.spacing.scroll = scroll_style(theme);
    style
}

/// The scroll bars of every scroll area a pointer uses: a thumb that floats over the content's
/// right edge and stays drawn at rest while the content runs past the area, in the palette's pane
/// thumb colour.
/// egui draws the thumb in the widgets' ink at an opacity, so the opacity is the one that lays the
/// ink over the panel as the thumb colour.
#[must_use]
pub fn scroll_style(theme: Theme) -> ScrollStyle {
    let Palette {
        ink,
        panel,
        pane_scroll_thumb,
        ..
    } = *Palette::of(theme);
    let rest = thumb_opacity(ink, panel, pane_scroll_thumb);
    ScrollStyle {
        bar_width: scroll::WIDTH,
        floating_width: scroll::WIDTH,
        bar_outer_margin: scroll::MARGIN,
        dormant_handle_opacity: rest,
        active_handle_opacity: rest,
        interact_handle_opacity: (rest * scroll::HOVER_DARKEN).min(1.0),
        dormant_background_opacity: 0.0,
        active_background_opacity: 0.0,
        interact_background_opacity: 0.0,
        ..ScrollStyle::floating()
    }
}

/// How wide egui is told a bar is that takes no press: a rectangle of a width below none is under
/// no pointer.
const NO_PRESS: f32 = -1.0;

/// The scroll bars of every scroll area on a touch screen, where a finger pushes the content in
/// place of dragging a bar (viewer.md 「포인터 없이」): a press goes to what stands under a bar, and
/// a bar is drawn only while the content moves. `pushed` says that the last press pushed the
/// content; the bar it showed fades when the finger is lifted, and the next press shows none.
#[must_use]
pub fn touch_scroll_style(theme: Theme, pushed: bool) -> ScrollStyle {
    let dragged = scroll_style(theme);
    ScrollStyle {
        // egui takes a press on a bar in `bar_width` and draws a bar no pointer is over in
        // `floating_width`.
        bar_width: NO_PRESS,
        dormant_handle_opacity: 0.0,
        active_handle_opacity: match pushed {
            true => dragged.active_handle_opacity,
            false => 0.0,
        },
        ..dragged
    }
}

/// Gives the styles of `ctx` the scroll bars `bars` says for each theme, unless they have them
/// already.
pub fn set_scroll_style(ctx: &Context, bars: impl Fn(Theme) -> ScrollStyle) {
    for theme in [Theme::Light, Theme::Dark] {
        let bars = bars(theme);
        if ctx.style_of(theme).spacing.scroll != bars {
            ctx.style_mut_of(theme, |style| style.spacing.scroll = bars);
        }
    }
}

/// The opacity at which `ink` laid over `panel` gives `thumb`, read on the red channel (the
/// palette's greys share it).
fn thumb_opacity(ink: Color32, panel: Color32, thumb: Color32) -> f32 {
    let span = f32::from(ink.r()) - f32::from(panel.r());
    if span == 0.0 {
        return 1.0;
    }
    ((f32::from(thumb.r()) - f32::from(panel.r())) / span).clamp(0.0, 1.0)
}

/// The visuals of the look in `theme`, drawn in its palette: the chrome colour behind panels, the panel colour of
/// windows and fields, the hover and pressed colours, the selection and error colours.
#[must_use]
pub fn visuals(theme: Theme) -> Visuals {
    let Palette {
        chrome,
        error,
        field_border,
        hover,
        ink,
        ink_3,
        line_soft,
        message_warning,
        pane,
        panel,
        popover_border,
        pressed,
        select,
        ..
    } = *Palette::of(theme);
    let dark_mode = theme == Theme::Dark;
    let widget = |fill: Color32, stroke: Color32| WidgetVisuals {
        bg_fill: fill,
        weak_bg_fill: fill,
        bg_stroke: Stroke::new(LINE_WIDTH, stroke),
        corner_radius: CornerRadius::same(button::RADIUS),
        fg_stroke: Stroke::new(LINE_WIDTH, ink),
        expansion: 0.0,
    };
    let mut visuals = Visuals {
        dark_mode,
        override_text_color: None,
        widgets: Widgets {
            noninteractive: widget(panel, line_soft),
            inactive: widget(panel, field_border),
            hovered: widget(hover, field_border),
            active: widget(pressed, field_border),
            open: widget(pressed, field_border),
        },
        selection: Selection {
            bg_fill: select.gamma_multiply(SELECTION_OPACITY),
            stroke: Stroke::new(LINE_WIDTH, select),
        },
        hyperlink_color: select,
        faint_bg_color: pane,
        extreme_bg_color: panel,
        text_edit_bg_color: Some(panel),
        warn_fg_color: message_warning.icon,
        error_fg_color: error,
        window_corner_radius: CornerRadius::same(popover::RADIUS),
        window_shadow: popover::SHADOW,
        window_fill: panel,
        window_stroke: Stroke::new(LINE_WIDTH, popover_border),
        menu_corner_radius: CornerRadius::same(popover::RADIUS),
        panel_fill: chrome,
        popup_shadow: popover::SHADOW,
        ..if dark_mode {
            Visuals::dark()
        } else {
            Visuals::light()
        }
    };
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(LINE_WIDTH, ink);
    visuals.weak_text_color = Some(ink_3);
    visuals.text_cursor.stroke = Stroke::new(LINE_WIDTH, ink);
    visuals.code.bg_color = panel;
    // Grids lay out fields and labels; no screen draws a grid's rows in stripes.
    visuals.grid.striped = false;
    visuals
}

/// The theme preference an app's chosen theme draws with: `None` follows the system's, which
/// egui reads frame by frame.
#[must_use]
pub fn theme_preference(dark: Option<bool>) -> ThemePreference {
    match dark {
        None => ThemePreference::System,
        Some(false) => ThemePreference::Light,
        Some(true) => ThemePreference::Dark,
    }
}

/// Applies the theme preference of `dark` to `ctx` when it differs: a switch repaints the chrome
/// in the other palette and rebuilds nothing.
pub fn apply_theme(ctx: &Context, dark: Option<bool>) {
    let theme = theme_preference(dark);
    if ctx.options(|o| o.theme_preference) != theme {
        ctx.set_theme(theme);
    }
}

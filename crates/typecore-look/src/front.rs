//! Whether the window a context draws is the one in front, and how the chrome of a window behind
//! another is drawn: PowerPoint 16.114 draws its title bar, tab row and ribbon on a darker ground
//! ([`chrome_colors`]) and what stands on them faded ([`fade`]). What it leaves at its strength there
//! ([`ground`], [`whole`]) is the ground of a field, of a gallery and of a button that is on, a list
//! field's words, the icon before a field, the lines between groups and the mark of the tab shown; the
//! panes, the pages and the status bar are drawn alike in both (measured; viewer.md 「색」 「뒤에 있는
//! 창의 크롬」).
//!
//! A shell with windows of its own takes the state from each window's keyboard focus at the start of
//! the window's frame ([`follow`]). A page in a browser and an embed say nothing and are drawn as the
//! window in front. A frame stores one flag and reads it; nothing is made.

use egui::{Context, Id, Painter, Ui};

use crate::palette::Palette;
use crate::tokens::behind;

/// Where the flag of the window `ctx` draws is kept.
fn slot(ctx: &Context) -> Id {
    Id::unique("typecore-look window in front").with(ctx.viewport_id())
}

/// Whether the window `ctx` draws is the one in front.
#[must_use]
pub fn in_front(ctx: &Context) -> bool {
    let slot = slot(ctx);
    ctx.data(|d| d.get_temp(slot)).unwrap_or(true)
}

/// Takes whether the window `ctx` draws is the one in front from its keyboard focus. The shell of an app
/// with windows of its own calls it at the start of each window's frame.
pub fn follow(ctx: &Context) {
    let slot = slot(ctx);
    let focused = ctx.input(|i| i.focused);
    ctx.data_mut(|d| d.insert_temp(slot, focused));
}

/// The palette of what makes up the chrome of the window `ui` stands in.
#[must_use]
pub fn chrome_colors(ui: &Ui) -> &'static Palette {
    let ctx = ui.ctx();
    match in_front(ctx) {
        true => Palette::of(ctx.theme()),
        false => Palette::behind(ctx.theme()),
    }
}

/// Fades what `ui` draws from here on when its window is behind another: what stands on the chrome.
pub fn fade(ui: &mut Ui) {
    if !in_front(ui.ctx()) {
        ui.multiply_opacity(behind::OPACITY);
    }
}

/// The painter of `ui` for what keeps its strength on chrome that is faded.
#[must_use]
pub fn ground(ui: &Ui) -> Painter {
    let mut painter = ui.painter().clone();
    if !in_front(ui.ctx()) {
        painter.set_opacity(1.0);
    }
    painter
}

/// Draws `add`, a widget or a part of one that keeps its strength on chrome that is faded.
pub fn whole<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let faded = ui.opacity();
    if !in_front(ui.ctx()) {
        ui.set_opacity(1.0);
    }
    let drawn = add(ui);
    ui.set_opacity(faded);
    drawn
}

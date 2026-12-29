//! A row of colour swatches to choose one from (mockup `vwSwatches`, `.vw-sw`): the pen's ink
//! colours and the laser pointer's in the settings and the pen menu.

use egui::{Color32, Pos2, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo, vec2};
use typecore_l10n::ScreenText;

use crate::form::Metrics;
use crate::palette::colors;
use crate::tokens::swatch::{
    BORDER, BORDER_WIDTH, GAP, MARK, MARK_ON_DARK, MARK_ON_LIGHT, MARK_WIDTH, RING, RING_GAP,
    RING_WIDTH, SIDE,
};

/// The colours `swatches`, each named for a screen reader, `chosen` ringed in the selection
/// colour; a press chooses one.
#[derive(Debug)]
pub struct Swatches<'a> {
    swatches: &'a [(Color32, ScreenText)],
    chosen: Option<usize>,
    marked: &'a [usize],
    /// Whether they stand in a setting's row ([`Swatches::in_row`]).
    in_row: bool,
}

impl<'a> Swatches<'a> {
    #[must_use]
    pub fn new(swatches: &'a [(Color32, ScreenText)], chosen: Option<usize>) -> Self {
        Swatches {
            swatches,
            chosen,
            marked: &[],
            in_row: false,
        }
    }

    /// The swatches at the places `marked` drawn with a check over them: what sets them apart is
    /// the caller's to say, in a line beside the row and in their names.
    #[must_use]
    pub fn marked(mut self, marked: &'a [usize]) -> Self {
        self.marked = marked;
        self
    }

    /// Lets a finger press each swatch around its disc as well: in a target, up to the middle of
    /// the space between two of them (viewer.md 「터치 치수」 터치 목표).
    #[must_use]
    pub(super) fn in_row(mut self) -> Self {
        self.in_row = true;
        self
    }

    /// Draws the row; the swatch pressed this frame.
    pub fn show(self, ui: &mut Ui) -> Option<usize> {
        let around = match self.in_row {
            true => ((Metrics::of(ui).min_target - SIDE) / 2.0).max(0.0),
            false => 0.0,
        };
        let last = self.swatches.len().saturating_sub(1);
        let mut picked = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for (i, (color, name)) in self.swatches.iter().enumerate() {
                // How far the target reaches past the disc at the left and at the right.
                let beside = [i == 0, i == last].map(|end| match end {
                    true => around,
                    false => around.min(GAP / 2.0),
                });
                let target = |disc: Rect| {
                    Rect::from_min_max(
                        disc.min - vec2(beside[0], around),
                        disc.max + vec2(beside[1], around),
                    )
                };
                let (disc, response) = swatch(ui, *color, name, self.chosen == Some(i), target);
                if self.marked.contains(&i) {
                    paint_mark(ui, disc.center(), *color);
                }
                if response.clicked() {
                    picked = Some(i);
                }
            }
        });
        picked
    }
}

/// A check over the swatch of `color` around `center`, black or white, whichever stands out on it.
fn paint_mark(ui: &Ui, center: Pos2, color: Color32) {
    let ink = match color.intensity() > 0.5 {
        true => MARK_ON_LIGHT,
        false => MARK_ON_DARK,
    };
    let side = MARK / 2.0;
    let points = [
        center + vec2(-side, 0.0),
        center + vec2(-side / 3.0, side * 2.0 / 3.0),
        center + vec2(side, -side * 2.0 / 3.0),
    ];
    ui.painter()
        .line(points.to_vec(), Stroke::new(MARK_WIDTH, ink));
}

/// One swatch: a disc `SIDE` across with a faint border; chosen, a white ring and a ring of the
/// selection colour around it. Where the disc stands, and the presses `target` takes around it.
fn swatch(
    ui: &mut Ui,
    color: Color32,
    name: &ScreenText,
    chosen: bool,
    target: impl Fn(Rect) -> Rect,
) -> (Rect, Response) {
    let (disc, response) = ui.allocate_exact_size(vec2(SIDE, SIDE), Sense::click());
    let response = match target(disc) {
        target if target == disc => response,
        target => ui.interact(target, response.id, Sense::click()),
    };
    let painter = ui.painter();
    let center = disc.center();
    let radius = SIDE / 2.0;
    painter.circle_filled(center, radius, color);
    painter.circle_stroke(center, radius, Stroke::new(BORDER_WIDTH, BORDER));
    if chosen {
        painter.circle_stroke(center, radius + RING_GAP / 2.0, Stroke::new(RING_GAP, RING));
        painter.circle_stroke(
            center,
            radius + RING_GAP + RING_WIDTH / 2.0,
            Stroke::new(RING_WIDTH, colors(ui).select),
        );
    }
    if response.has_focus() {
        painter.rect_stroke(
            Rect::from_center_size(center, vec2(SIDE, SIDE)).expand(RING_GAP + RING_WIDTH + 1.0),
            2.0,
            Stroke::new(BORDER_WIDTH, colors(ui).accent),
            StrokeKind::Outside,
        );
    }
    let name = name.as_str().to_owned();
    response
        .widget_info(move || WidgetInfo::selected(Role::RadioButton, true, chosen, name.clone()));
    (disc, response)
}

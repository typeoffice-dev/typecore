//! The shape of the pointer over the page, which shows what a press where it stands takes.

use egui::CursorIcon;
use typecore_render::boxes::edit::TableSpot;

use super::{Drag, EditState};
use crate::hit::Answers;

impl EditState {
    /// The shape of the pointer over the page point `at`, the page shown at `scale` screen
    /// points a page px: over the spot of a table an arrow to what a press there takes, kept
    /// while a drag goes on from it (PowerPoint 16.114, measured). None where the canvas asks
    /// for no shape of its own.
    pub(crate) fn pointer_shape(
        &self,
        slide: &dyn Answers,
        at: (f64, f64),
        scale: f64,
    ) -> Option<CursorIcon> {
        let spot = match &self.drag {
            Some(Drag::Spot(spot)) => *spot,
            Some(_) => return None,
            None if self.armed => return None,
            None => slide.table_spot(at.0, at.1, scale)?.1,
        };
        Some(match spot {
            TableSpot::Rows { past: false, .. } => CursorIcon::ResizeEast,
            TableSpot::Rows { past: true, .. } => CursorIcon::ResizeWest,
            TableSpot::Columns { past: false, .. } => CursorIcon::ResizeSouth,
            TableSpot::Columns { past: true, .. } => CursorIcon::ResizeNorth,
            TableSpot::Words { .. } => CursorIcon::ResizeNorthEast,
        })
    }
}

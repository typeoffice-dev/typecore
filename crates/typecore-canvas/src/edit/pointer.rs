//! The shape of the pointer over the page, which shows what a press where it stands takes.

use egui::CursorIcon;
use typecore_draw::NodeKey;
use typecore_render::boxes::edit::{TableLine, TableSpot};

use super::{Drag, EditState};
use crate::hit::Answers;

impl EditState {
    /// The table and its spot at the page point `at`, by what is selected
    /// ([`Answers::table_spot`]).
    pub(super) fn table_spot(
        &self,
        slide: &dyn Answers,
        at: (f64, f64),
        scale: f64,
    ) -> Option<(NodeKey, TableSpot)> {
        let selected = match self.selected.as_slice() {
            [one] => Some(one),
            _ => None,
        };
        slide.table_spot(at.0, at.1, scale, selected)
    }

    /// The shape of the pointer over the page point `at`, the page shown at `scale` screen
    /// points a page px: over the spot of a table an arrow to what a press there takes, or the
    /// two a line of it can be dragged along, kept while a drag goes on from it (PowerPoint
    /// 16.114, measured). None where the canvas asks for no shape of its own.
    pub(crate) fn pointer_shape(
        &self,
        slide: &dyn Answers,
        at: (f64, f64),
        scale: f64,
    ) -> Option<CursorIcon> {
        let spot = match &self.drag {
            Some(Drag::Spot(spot)) => *spot,
            Some(Drag::GridLine { line, .. }) => TableSpot::Line(*line),
            Some(_) => return None,
            None if self.armed => return None,
            None => self.table_spot(slide, at, scale)?.1,
        };
        Some(match spot {
            TableSpot::Frame => CursorIcon::Move,
            TableSpot::Rows { past: false, .. } => CursorIcon::ResizeEast,
            TableSpot::Rows { past: true, .. } => CursorIcon::ResizeWest,
            TableSpot::Columns { past: false, .. } => CursorIcon::ResizeSouth,
            TableSpot::Columns { past: true, .. } => CursorIcon::ResizeNorth,
            TableSpot::Words { .. } => CursorIcon::ResizeNorthEast,
            TableSpot::Line(TableLine::Column { .. }) => CursorIcon::ResizeColumn,
            TableSpot::Line(TableLine::Row { .. }) => CursorIcon::ResizeRow,
        })
    }
}

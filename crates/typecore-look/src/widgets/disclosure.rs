//! A tree row's disclosure: the chevron that opens and closes a group of rows, pointing right
//! while the group is closed and down while it is open, as PowerPoint 16.114 draws it in
//! 「하이퍼링크 삽입」's 「이 문서」 and in 「선택 창」. The row that holds it is a tree item with a
//! level, expanded or collapsed while it is a group ([`tree_item`]).
//!
//! Both take plain values: the caller keeps which groups are open and places the disclosure.

use egui::accesskit::Role;
use egui::{Color32, Id, Rect, Response, Sense, Ui, Vec2, WidgetInfo};

use crate::Look;
use crate::icons::{Icon, IconSize};

/// The disclosure of the group named `name`, pressed within `rect`, its chevron drawn in `ink`
/// at the centre of `rect`.
#[derive(Debug)]
pub struct Disclosure<'a> {
    look: &'a Look,
    name: &'a str,
    open: bool,
    rect: Rect,
    ink: Color32,
}

impl<'a> Disclosure<'a> {
    #[must_use]
    pub fn new(look: &'a Look, name: &'a str, open: bool, rect: Rect, ink: Color32) -> Self {
        Disclosure {
            look,
            name,
            open,
            rect,
            ink,
        }
    }

    /// Draws the disclosure under `id`; whether it was pressed this frame. Screen readers read it
    /// as a disclosure triangle named after its group, expanded while the group is open.
    pub fn show(self, ui: &mut Ui, id: Id) -> bool {
        let toggle = ui.interact(self.rect, id, Sense::click());
        let side = f32::from(IconSize::S12.points());
        let chevron = match self.open {
            true => Icon::ChevronDown,
            false => Icon::ChevronRight,
        };
        self.look.paint_icon(
            ui,
            chevron,
            IconSize::S12,
            self.rect.center() - Vec2::splat(side / 2.0),
            self.ink,
            true,
        );
        let named = self.name.to_owned();
        toggle.widget_info(move || {
            WidgetInfo::labeled(Role::DisclosureTriangle, true, named.clone())
        });
        let open = self.open;
        ui.ctx()
            .accesskit_node_builder(toggle.id, |node| node.set_expanded(open));
        toggle.clicked()
    }
}

/// Names the row `response` to screen readers as a tree item read `name`, chosen while `on`, at
/// `level` (0 at the top), expanded or collapsed when `open` is given (a group's row).
pub fn tree_item(
    ui: &Ui,
    response: &Response,
    name: &str,
    on: bool,
    level: usize,
    open: Option<bool>,
) {
    let read = name.to_owned();
    response.widget_info(move || WidgetInfo::selected(Role::TreeItem, true, on, &read));
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_level(level + 1);
        if let Some(open) = open {
            node.set_expanded(open);
        }
    });
}

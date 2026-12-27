//! A frame's keys in the order they were pressed. egui moves the keyboard focus on Tab while it
//! draws a frame, and a widget the focus arrives at then reads the whole frame's Space and Enter
//! as its own click: a space typed in a field just before Tab opens the list behind it. A frame
//! that holds a Tab and a Space or Enter is therefore cut where the second of them was pressed
//! and the rest waits for the next frame, so a list, a button or a check box takes Space or Enter
//! only when it had the focus as the frame began.

use egui::{Context, Event, Key, Plugin, RawInput, Ui, ViewportIdMap};

/// The events a cut frame left for its viewport's next one.
#[derive(Default)]
pub(crate) struct KeyOrder {
    held: ViewportIdMap<Vec<Event>>,
}

impl Plugin for KeyOrder {
    fn debug_name(&self) -> &'static str {
        "key order"
    }

    fn input_hook(&mut self, _ctx: &Context, input: &mut RawInput) {
        if let Some(mut events) = self.held.remove(&input.viewport_id) {
            events.append(&mut input.events);
            input.events = events;
        }
        if let Some(at) = cut(&input.events) {
            self.held
                .insert(input.viewport_id, input.events.split_off(at));
        }
    }

    fn on_end_pass(&mut self, ui: &mut Ui) {
        if self.held.contains_key(&ui.ctx().viewport_id()) {
            ui.ctx().request_repaint();
        }
    }
}

/// The first event that may not share the frame with those before it: a Tab after a Space or an
/// Enter, or one of those after a Tab.
fn cut(events: &[Event]) -> Option<usize> {
    let (mut moved, mut activated) = (false, false);
    events.iter().position(|event| {
        let Event::Key {
            key, pressed: true, ..
        } = event
        else {
            return false;
        };
        match key {
            Key::Tab => {
                moved = true;
                activated
            }
            Key::Space | Key::Enter => {
                activated = true;
                moved
            }
            _ => false,
        }
    })
}

#[cfg(test)]
mod tests {
    use egui::{Context, Event, Key, Modifiers, Plugin as _, RawInput, ViewportId};

    use super::KeyOrder;

    fn key(key: Key) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }
    }

    #[test]
    fn what_a_cut_frame_holds_goes_to_its_own_viewport() {
        let (ctx, mut order) = (Context::default(), KeyOrder::default());
        let input = |viewport_id, events| RawInput {
            viewport_id,
            events,
            ..RawInput::default()
        };
        let other = ViewportId::from_hash_of("other");
        let mut first = input(ViewportId::ROOT, vec![key(Key::Space), key(Key::Tab)]);
        order.input_hook(&ctx, &mut first);
        assert_eq!(first.events, [key(Key::Space)]);
        let mut second = input(other, Vec::new());
        order.input_hook(&ctx, &mut second);
        assert!(second.events.is_empty());
        let mut third = input(ViewportId::ROOT, vec![key(Key::A)]);
        order.input_hook(&ctx, &mut third);
        assert_eq!(third.events, [key(Key::Tab), key(Key::A)]);
    }
}

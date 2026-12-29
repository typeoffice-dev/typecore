use egui::{Event, ImeEvent, Key, Modifiers, Pos2};
use typecore_draw::{Affine, DisplayList, NodeKey, Point, Rect};
use typecore_render::boxes::edit::{ElementGeometry, PlacedSite};
use typecore_render::boxes::text::SlideText;
use typecore_render::boxes::{ElementBox, element_at};
use typecore_text::editing::{Cursor, Placed, TextPos};

use super::*;
use crate::hit::Target;
use crate::view_lines::Guide;

/// A slide of boxes alone: no edit geometry and no words, what a unit test can build. The
/// press lands on the smallest box around the point.
pub(super) struct Boxes(pub(super) Vec<ElementBox>);

impl Answers for Boxes {
    fn boxes(&self) -> &[ElementBox] {
        &self.0
    }
    fn elements(&self) -> &[ElementGeometry] {
        &[]
    }
    fn body(&self, _: &NodeKey, _: Option<(usize, usize)>) -> Option<Placed<'_>> {
        None
    }
    fn on_glyph(&self, _: &NodeKey, _: Option<(usize, usize)>, _: f64, _: f64) -> bool {
        false
    }
    fn holds_text(&self, _: &NodeKey) -> bool {
        false
    }
    fn text(&self) -> SlideText<'_> {
        let list = DisplayList::new(1.0, 1.0).expect("a list of one px");
        SlideText::new(&list, &[])
    }
    fn target(&self, x: f64, y: f64, _: f64) -> Option<Target> {
        let key = element_at(&self.0, x, y)?.clone();
        let top = self.0.iter().find(|b| b.key == key)?.top.clone();
        Some(Target {
            key,
            top,
            glyph: false,
            cell: None,
        })
    }
    fn sites_at(
        &self,
        _: f64,
        _: f64,
        _: f64,
        _: Option<&NodeKey>,
    ) -> Option<(NodeKey, Vec<PlacedSite>)> {
        None
    }
}

/// A press at `at` on `slide`, landing where the slide says.
fn press(s: &mut EditState, slide: &Boxes, at: (f64, f64), modifiers: Modifiers) -> Vec<Intent> {
    let target = slide.target(at.0, at.1, 1.0);
    s.press(slide, target, at, None, modifiers)
}

fn release(s: &mut EditState, slide: &Boxes, at: (f64, f64)) -> Option<Intent> {
    s.release(slide, at, 1.0, false)
}

fn key(k: &str) -> NodeKey {
    NodeKey::new(k).unwrap()
}

fn element(k: &str, top: &str, r: Rect) -> ElementBox {
    ElementBox {
        key: key(k),
        top: key(top),
        rect: Some(r),
    }
}

/// The element `t` at (0, 0, 100, 40), the element `p` at (200, 0, 50, 50), the group `g` at
/// (0, 100, 100, 100) with its child `g.1` at (10, 110, 20, 20), and `e`, which draws nothing.
fn boxes() -> Boxes {
    Boxes(vec![
        element("t", "t", Rect::new(0.0, 0.0, 100.0, 40.0)),
        element("p", "p", Rect::new(200.0, 0.0, 50.0, 50.0)),
        element("g", "g", Rect::new(0.0, 100.0, 100.0, 100.0)),
        element("g.1", "g", Rect::new(10.0, 110.0, 20.0, 20.0)),
        ElementBox {
            key: key("e"),
            top: key("e"),
            rect: None,
        },
    ])
}

fn pressed(k: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key: k,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

fn no_text(_: &NodeKey) -> bool {
    false
}

fn keys(ks: &[&str]) -> Vec<NodeKey> {
    ks.iter().map(|k| key(k)).collect()
}

#[test]
fn a_press_selects_the_element_under_it_and_a_press_on_nothing_clears_it() {
    let boxes = boxes();
    let mut s = EditState::default();
    assert_eq!(
        press(&mut s, &boxes, (220.0, 20.0), Modifiers::NONE),
        [Intent::Select(keys(&["p"]))]
    );
    assert_eq!(s.selected, keys(&["p"]));
    assert_eq!(
        release(&mut s, &boxes, (220.0, 20.0)),
        None,
        "a press that went nowhere moves nothing"
    );
    assert_eq!(press(&mut s, &boxes, (220.0, 20.0), Modifiers::NONE), []);
    assert_eq!(
        press(&mut s, &boxes, (500.0, 500.0), Modifiers::NONE),
        [Intent::Select(Vec::new())]
    );
    assert!(s.selected.is_empty());
    assert_eq!(
        release(&mut s, &boxes, (500.0, 500.0)),
        None,
        "an empty rectangle"
    );
    assert_eq!(s.drag, None);
}

#[test]
fn a_drag_moves_the_element_by_how_far_the_pointer_went() {
    let boxes = boxes();
    let mut s = EditState::default();
    press(&mut s, &boxes, (210.0, 10.0), Modifiers::NONE);
    assert_eq!(
        s.dragged(&boxes, (215.0, 30.0), 1.0, false),
        Some(Dragged::Maps(vec![(
            key("p"),
            Affine::translate(5.0, 20.0)
        )]))
    );
    assert_eq!(
        release(&mut s, &boxes, (215.0, 30.0)),
        Some(Intent::Move {
            keys: keys(&["p"]),
            dx: 5.0,
            dy: 20.0
        })
    );
}

#[test]
fn what_is_dragged_composed_in_or_typed_and_not_settled_is_in_hand_and_a_selection_is_not() {
    let boxes = boxes();
    let mut s = EditState::default();
    assert!(s.in_hand().is_empty());
    press(&mut s, &boxes, (210.0, 10.0), Modifiers::NONE);
    assert_eq!(s.in_hand(), keys(&["p"]), "from the press on");
    release(&mut s, &boxes, (215.0, 30.0));
    assert_eq!(s.selected, keys(&["p"]));
    assert!(s.in_hand().is_empty(), "let go, it is only selected");

    let start = TextPos::default();
    s.editing = Some(Words::at(key("p"), None, start));
    assert!(s.in_hand().is_empty(), "the caret alone holds nothing");
    let typed = Intent::Replace {
        key: key("p"),
        cell: None,
        range: TextSpan::between(start, start),
        text: "a".to_owned(),
        steps: None,
    };
    s.queued(vec![typed]);
    s.drag = Some(Drag::Adjust {
        key: key("q"),
        index: 0,
        from: (0.0, 0.0),
    });
    assert_eq!(s.in_hand(), keys(&["q", "p"]));
    s.settle(Settled::Built);
    assert_eq!(s.in_hand(), keys(&["q"]));
}

#[test]
fn a_drag_of_a_part_holds_the_element_the_part_is_of_and_a_draw_holds_none() {
    let mut s = EditState::default();
    let q = key("q");
    let from = (0.0, 0.0);
    let start = Cropped {
        frame: ElementFrame::default(),
        src: CropRect::default(),
    };
    for drag in [
        Drag::Span {
            key: q.clone(),
            from,
        },
        Drag::Crop {
            key: q.clone(),
            part: CropPart::Place,
            from,
            start,
        },
        Drag::Gap {
            layout: q.clone(),
            axis: Axis::Row,
            from,
        },
        Drag::Padding {
            layout: q.clone(),
            edge: Edge::Top,
            from,
        },
        Drag::Border {
            layout: q.clone(),
            axis: Axis::Column,
            border: 0,
            from,
        },
        Drag::GridLine {
            table: q.clone(),
            line: TableLine::Row { line: 1 },
            from,
        },
    ] {
        s.drag = Some(drag);
        assert_eq!(s.in_hand(), keys(&["q"]), "{:?}", s.drag);
    }
    for drag in [Drag::Draw { from }, Drag::Line { from }, Drag::Insert] {
        s.drag = Some(drag);
        assert!(s.in_hand().is_empty(), "{:?}", s.drag);
    }
}

#[test]
fn shift_and_command_presses_add_a_release_in_place_takes_out_and_a_drag_moves_them_all() {
    let boxes = boxes();
    let mut s = EditState::default();
    press(&mut s, &boxes, (10.0, 10.0), Modifiers::NONE);
    release(&mut s, &boxes, (10.0, 10.0));
    assert_eq!(
        press(&mut s, &boxes, (220.0, 20.0), Modifiers::SHIFT),
        [Intent::Select(keys(&["t", "p"]))]
    );
    release(&mut s, &boxes, (220.0, 20.0));
    assert_eq!(
        press(&mut s, &boxes, (20.0, 120.0), Modifiers::COMMAND),
        [Intent::Select(keys(&["t", "p", "g"]))],
        "a member's group"
    );
    release(&mut s, &boxes, (20.0, 120.0));
    // ⌘ on an element selected: a drag moves the whole selection with it (PowerPoint 16.114
    // moved it), and only a release where it was pressed takes it out.
    assert_eq!(press(&mut s, &boxes, (10.0, 10.0), Modifiers::COMMAND), []);
    assert_eq!(
        release(&mut s, &boxes, (13.0, 14.0)),
        Some(Intent::Move {
            keys: keys(&["t", "p", "g"]),
            dx: 3.0,
            dy: 4.0
        })
    );
    assert_eq!(press(&mut s, &boxes, (10.0, 10.0), Modifiers::SHIFT), []);
    assert_eq!(
        release(&mut s, &boxes, (10.0, 10.0)),
        Some(Intent::Select(keys(&["p", "g"]))),
        "a second press released in place takes it out"
    );
    // A plain press on a selected element keeps the selection and moves every element in it.
    assert_eq!(press(&mut s, &boxes, (220.0, 20.0), Modifiers::NONE), []);
    assert_eq!(
        release(&mut s, &boxes, (223.0, 24.0)),
        Some(Intent::Move {
            keys: keys(&["p", "g"]),
            dx: 3.0,
            dy: 4.0
        })
    );
    // A plain press on an element not selected selects it alone.
    assert_eq!(
        press(&mut s, &boxes, (10.0, 10.0), Modifiers::NONE),
        [Intent::Select(keys(&["t"]))]
    );
}

#[test]
fn a_rectangle_selects_the_slide_elements_wholly_inside_it() {
    let boxes = boxes();
    let mut s = EditState::default();
    press(&mut s, &boxes, (-10.0, -10.0), Modifiers::NONE);
    assert_eq!(
        s.dragged(&boxes, (120.0, 45.0), 1.0, false),
        Some(Dragged::Marquee(Rect::new(-10.0, -10.0, 130.0, 55.0)))
    );
    // `p` is cut by the rectangle; `g.1` lies inside it but is a group's child.
    assert_eq!(
        release(&mut s, &boxes, (220.0, 210.0)),
        Some(Intent::Select(keys(&["t", "g"])))
    );
    // Drawn from the other corner with ⇧, it adds to what was selected.
    press(&mut s, &boxes, (260.0, 60.0), Modifiers::SHIFT);
    assert_eq!(
        release(&mut s, &boxes, (190.0, -5.0)),
        Some(Intent::Select(keys(&["t", "g", "p"])))
    );
    // A rectangle around nothing new changes nothing.
    press(&mut s, &boxes, (300.0, 300.0), Modifiers::SHIFT);
    assert_eq!(release(&mut s, &boxes, (400.0, 400.0)), None);
}

#[test]
fn a_side_dragged_past_the_opposite_one_stops_on_it() {
    let r = Rect::new(0.0, 0.0, 10.0, 10.0);
    assert_eq!(
        Side::Left.drag(r, 30.0, 0.0),
        Rect::new(10.0, 0.0, 0.0, 10.0)
    );
    assert_eq!(
        Side::BottomRight.drag(r, 5.0, -4.0),
        Rect::new(0.0, 0.0, 15.0, 6.0)
    );
    for side in Side::ALL {
        assert_eq!(side.drag(r, 0.0, 0.0), r, "{side:?}");
    }
}

#[test]
fn a_press_on_a_group_member_selects_the_group_and_the_next_press_the_member() {
    let boxes = boxes();
    let mut s = EditState::default();
    assert_eq!(
        press(&mut s, &boxes, (20.0, 120.0), Modifiers::NONE),
        [Intent::Select(keys(&["g"]))],
        "the first press takes the group"
    );
    release(&mut s, &boxes, (20.0, 120.0));
    assert_eq!(
        press(&mut s, &boxes, (20.0, 120.0), Modifiers::NONE),
        [Intent::Select(keys(&["g.1"]))],
        "the second the member"
    );
    release(&mut s, &boxes, (20.0, 120.0));
    assert_eq!(
        press(&mut s, &boxes, (20.0, 120.0), Modifiers::NONE),
        [],
        "the member stays selected"
    );
    release(&mut s, &boxes, (20.0, 120.0));
    // Once another element is selected, the group comes first again.
    press(&mut s, &boxes, (10.0, 10.0), Modifiers::NONE);
    release(&mut s, &boxes, (10.0, 10.0));
    assert_eq!(
        press(&mut s, &boxes, (20.0, 120.0), Modifiers::NONE),
        [Intent::Select(keys(&["g"]))]
    );
}

#[test]
fn tab_walks_the_slide_elements_in_drawing_order_and_wraps() {
    let boxes = boxes();
    let tab = pressed(Key::Tab, Modifiers::NONE);
    let back = pressed(Key::Tab, Modifiers::SHIFT);
    let mut s = EditState::default();
    assert_eq!(
        s.event(&tab, &boxes, no_text).into_iter().next(),
        Some(Intent::Select(keys(&["t"])))
    );
    assert_eq!(
        s.event(&tab, &boxes, no_text).into_iter().next(),
        Some(Intent::Select(keys(&["p"])))
    );
    assert_eq!(
        s.event(&tab, &boxes, no_text).into_iter().next(),
        Some(Intent::Select(keys(&["g"]))),
        "an element drawing nothing is not taken, nor a child with no edit geometry"
    );
    assert_eq!(
        s.event(&tab, &boxes, no_text).into_iter().next(),
        Some(Intent::Select(keys(&["t"]))),
        "past the last, the first"
    );
    assert_eq!(
        s.event(&back, &boxes, no_text).into_iter().next(),
        Some(Intent::Select(keys(&["g"])))
    );
    // From a child, Tab goes on from where the child is drawn.
    s.selected = keys(&["g.1"]);
    assert_eq!(
        s.event(&tab, &boxes, no_text).into_iter().next(),
        Some(Intent::Select(keys(&["t"])))
    );
    s.selected = keys(&["g.1"]);
    assert_eq!(
        s.event(&back, &boxes, no_text).into_iter().next(),
        Some(Intent::Select(keys(&["g"]))),
        "⇧Tab from a child takes its group"
    );
    let mut empty = EditState::default();
    assert_eq!(
        empty.event(&back, &boxes, no_text).into_iter().next(),
        Some(Intent::Select(keys(&["g"]))),
        "⇧Tab with nothing selected takes the last"
    );
}

#[test]
fn command_a_selects_every_slide_element() {
    let boxes = boxes();
    let all = pressed(Key::A, Modifiers::COMMAND);
    let mut s = EditState::default();
    assert_eq!(
        s.event(&all, &boxes, no_text).into_iter().next(),
        Some(Intent::Select(keys(&["t", "p", "g"])))
    );
    assert_eq!(
        s.event(&all, &boxes, no_text).into_iter().next(),
        None,
        "already selected"
    );
    assert_eq!(
        s.event(&pressed(Key::A, Modifiers::NONE), &boxes, no_text)
            .into_iter()
            .next(),
        None
    );
}

#[test]
fn enter_goes_into_the_words_of_the_one_element_selected_and_escape_comes_out() {
    let boxes = boxes();
    let has_text = |k: &NodeKey| k.as_str() == "t";
    let enter = pressed(Key::Enter, Modifiers::NONE);
    let escape = pressed(Key::Escape, Modifiers::NONE);
    let mut s = EditState {
        selected: keys(&["p"]),
        ..EditState::default()
    };
    assert_eq!(
        s.event(&enter, &boxes, has_text).into_iter().next(),
        None,
        "p draws no words"
    );
    s.selected = keys(&["t", "p"]);
    assert_eq!(
        s.event(&enter, &boxes, has_text).into_iter().next(),
        None,
        "two selected"
    );
    s.selected = keys(&["t"]);
    assert_eq!(
        s.event(&enter, &boxes, has_text).into_iter().next(),
        Some(Intent::Text(Some(Editing {
            key: key("t"),
            cell: None
        })))
    );
    // Inside the words the keys are the words': no nudge, no Tab, no ⌘A.
    for k in [Key::ArrowDown, Key::Tab, Key::A] {
        assert_eq!(
            s.event(&pressed(k, Modifiers::COMMAND), &boxes, has_text)
                .into_iter()
                .next(),
            None
        );
    }
    // A press inside the element stays in its words.
    assert_eq!(press(&mut s, &boxes, (50.0, 20.0), Modifiers::NONE), []);
    assert_eq!(s.editing.as_ref().map(|w| &w.key), Some(&key("t")));
    assert_eq!(
        s.event(&escape, &boxes, has_text).into_iter().next(),
        Some(Intent::Text(None))
    );
    assert_eq!(s.selected, keys(&["t"]), "the element stays selected");
    assert_eq!(
        s.event(&escape, &boxes, has_text).into_iter().next(),
        Some(Intent::Select(Vec::new()))
    );
    // A press on another element leaves the words and selects it.
    s.selected = keys(&["t"]);
    s.event(&enter, &boxes, has_text).into_iter().next();
    assert_eq!(
        press(&mut s, &boxes, (220.0, 20.0), Modifiers::NONE),
        [Intent::Text(None), Intent::Select(keys(&["p"]))]
    );
    assert_eq!(s.editing, None);
}

#[test]
fn arrows_nudge_the_selected_elements_and_escape_clears_them() {
    let boxes = boxes();
    let mut s = EditState::default();
    let down = pressed(Key::ArrowDown, Modifiers::NONE);
    assert_eq!(
        s.event(&down, &boxes, no_text).into_iter().next(),
        None,
        "nothing selected"
    );
    s.selected = keys(&["t", "p"]);
    assert_eq!(
        s.event(&down, &boxes, no_text).into_iter().next(),
        Some(Intent::Move {
            keys: keys(&["t", "p"]),
            dx: 0.0,
            dy: 1.0
        })
    );
    assert_eq!(
        s.event(&pressed(Key::Escape, Modifiers::NONE), &boxes, no_text)
            .into_iter()
            .next(),
        Some(Intent::Select(Vec::new()))
    );
    assert!(s.selected.is_empty());
}

#[test]
fn an_element_off_the_slide_is_selected_and_moved_like_any_other() {
    let mut boxes = boxes();
    boxes
        .0
        .push(element("away", "away", Rect::new(-300.0, 20.0, 80.0, 30.0)));
    let mut s = EditState::default();
    assert_eq!(
        press(&mut s, &boxes, (-260.0, 30.0), Modifiers::NONE),
        [Intent::Select(keys(&["away"]))]
    );
    assert_eq!(
        release(&mut s, &boxes, (-250.0, 30.0)),
        Some(Intent::Move {
            keys: keys(&["away"]),
            dx: 10.0,
            dy: 0.0
        })
    );
}

#[test]
fn a_draw_armed_takes_the_next_press_and_hands_back_the_box_dragged() {
    let slide = boxes();
    let mut s = EditState {
        selected: vec![key("p")],
        ..Default::default()
    };
    s.start_draw();
    // The press lands on an element and selects nothing: it starts the draw.
    assert!(press(&mut s, &slide, (10.0, 10.0), Modifiers::NONE).is_empty());
    assert_eq!(s.selected, vec![key("p")]);
    assert_eq!(
        s.dragged(&slide, (60.0, 30.0), 1.0, false),
        Some(Dragged::Draw(Rect::new(10.0, 10.0, 50.0, 20.0)))
    );
    // ⇧ makes it square on the longer side, towards the pointer.
    assert_eq!(
        s.dragged(&slide, (60.0, 30.0), 1.0, true),
        Some(Dragged::Draw(Rect::new(10.0, 10.0, 50.0, 50.0)))
    );
    assert_eq!(
        release(&mut s, &slide, (60.0, 30.0)),
        Some(Intent::Draw {
            from: (10.0, 10.0),
            to: Some((60.0, 30.0)),
        })
    );
    // One draw a time: the next press selects again.
    assert!(!s.armed);
    press(&mut s, &slide, (210.0, 10.0), Modifiers::NONE);
    assert_eq!(
        s.drag.as_ref().map(|d| matches!(d, Drag::Draw { .. })),
        Some(false)
    );
}

/// A box with a connection site at its middle, over the slide of [`boxes`].
struct Sited(Boxes);

impl Answers for Sited {
    fn boxes(&self) -> &[ElementBox] {
        self.0.boxes()
    }
    fn elements(&self) -> &[ElementGeometry] {
        self.0.elements()
    }
    fn body(&self, key: &NodeKey, cell: Option<(usize, usize)>) -> Option<Placed<'_>> {
        self.0.body(key, cell)
    }
    fn on_glyph(&self, key: &NodeKey, cell: Option<(usize, usize)>, x: f64, y: f64) -> bool {
        self.0.on_glyph(key, cell, x, y)
    }
    fn holds_text(&self, key: &NodeKey) -> bool {
        self.0.holds_text(key)
    }
    fn text(&self) -> SlideText<'_> {
        self.0.text()
    }
    fn target(&self, x: f64, y: f64, scale: f64) -> Option<Target> {
        self.0.target(x, y, scale)
    }
    fn sites_at(
        &self,
        x: f64,
        y: f64,
        _: f64,
        but: Option<&NodeKey>,
    ) -> Option<(NodeKey, Vec<PlacedSite>)> {
        let owner = element_at(&self.0.0, x, y)?.clone();
        let r = self.0.0.iter().find(|b| b.key == owner)?.rect?;
        let at = Point::new(r.x + r.width / 2.0, r.y + r.height / 2.0);
        let site = PlacedSite {
            index: 2,
            at,
            angle: 0.0,
        };
        (Some(&owner) != but).then(|| (owner, vec![site]))
    }
}

#[test]
fn a_line_armed_shows_the_sites_under_the_pointer_and_ends_on_those_near_it() {
    let slide = Sited(boxes());
    let r = slide.0.0[0].rect.unwrap();
    let owner = slide.0.0[0].key.clone();
    let (cx, cy) = (r.x + r.width / 2.0, r.y + r.height / 2.0);
    let site = Point::new(cx, cy);
    let mut s = EditState::default();
    s.start_line("line");
    // Before the press: the sites of the element under the pointer, no line yet.
    assert_eq!(
        s.dragged(&slide, (cx, cy), 1.0, false),
        Some(Dragged::Line {
            path: Vec::new(),
            sites: vec![site],
        })
    );
    let target = slide.target(cx + 2.0, cy, 1.0);
    let at = (cx + 2.0, cy);
    assert!(
        s.press(&slide, target, at, None, Modifiers::NONE)
            .is_empty()
    );
    let far = Point::new(cx + 400.0, cy + 90.0);
    assert_eq!(
        s.dragged(&slide, (far.x, far.y), 1.0, false),
        Some(Dragged::Line {
            path: vec![site, far],
            sites: Vec::new(),
        })
    );
    // ⇧ holds it level within 22.5 degrees.
    assert_eq!(
        s.release(&slide, (far.x, far.y), 1.0, true),
        Some(Intent::DrawLine {
            from: Attach::Site {
                key: owner,
                index: 2,
            },
            to: Some(Attach::Point { x: far.x, y: cy }),
        })
    );
    assert!(!s.armed);
    // A box armed afterwards is no line.
    s.start_line("line");
    s.start_draw();
    s.press(&slide, None, (900.0, 900.0), None, Modifiers::NONE);
    assert!(matches!(s.drag, Some(Drag::Draw { .. })));
}

#[test]
fn a_press_released_where_it_was_draws_in_the_default_size() {
    let slide = boxes();
    let mut s = EditState::default();
    s.start_draw();
    press(&mut s, &slide, (300.0, 300.0), Modifiers::NONE);
    // Less than `DRAW_CLICK` screen points away at scale 1.
    assert_eq!(
        s.release(&slide, (301.0, 301.0), 1.0, false),
        Some(Intent::Draw {
            from: (300.0, 300.0),
            to: None,
        })
    );
    // The same slide distance at a larger scale is a drag.
    s.start_draw();
    press(&mut s, &slide, (300.0, 300.0), Modifiers::NONE);
    assert_eq!(
        s.release(&slide, (301.0, 301.0), 4.0, false),
        Some(Intent::Draw {
            from: (300.0, 300.0),
            to: Some((301.0, 301.0)),
        })
    );
}

#[test]
fn escape_disarms_a_draw_and_keeps_the_selection() {
    let slide = boxes();
    let mut s = EditState {
        selected: vec![key("p")],
        ..Default::default()
    };
    s.start_draw();
    assert!(
        s.event(&pressed(Key::Escape, Modifiers::NONE), &slide, |_| false)
            .is_empty()
    );
    assert!(!s.armed);
    assert_eq!(s.selected, vec![key("p")]);
}

#[test]
fn a_place_asked_for_takes_the_next_press_and_keeps_the_selection() {
    let slide = boxes();
    let mut s = EditState {
        selected: vec![key("p")],
        ..Default::default()
    };
    s.start_pick();
    assert!(s.picks());
    // The press lands on another element: the question ends, nothing is selected or dragged.
    assert!(press(&mut s, &slide, (10.0, 10.0), Modifiers::NONE).is_empty());
    assert_eq!((s.picks(), s.drag.clone()), (false, None));
    assert_eq!(s.selected, vec![key("p")]);
    // The press after it selects again.
    assert_eq!(
        press(&mut s, &slide, (10.0, 10.0), Modifiers::NONE),
        [Intent::Select(keys(&["t"]))]
    );
}

#[test]
fn escape_and_another_selection_end_the_place_asked_for() {
    let slide = boxes();
    let mut s = EditState {
        selected: vec![key("p")],
        ..Default::default()
    };
    s.start_pick();
    let escape = pressed(Key::Escape, Modifiers::NONE);
    assert!(s.event(&escape, &slide, |_| false).is_empty());
    assert_eq!((s.picks(), s.selected.clone()), (false, vec![key("p")]));
    // Asked of `p`, the question is no longer one once `t` is selected.
    s.start_pick();
    s.selected = vec![key("t")];
    assert!(!s.picks());
    assert_eq!(
        press(&mut s, &slide, (210.0, 10.0), Modifiers::NONE),
        [Intent::Select(keys(&["p"]))]
    );
    // Of several elements no place is asked, and a draw armed ends the question.
    s.selected = keys(&["p", "t"]);
    s.start_pick();
    assert!(!s.picks());
    s.selected = keys(&["p"]);
    s.start_pick();
    s.start_draw();
    assert_eq!((s.picks(), s.armed), (false, true));
    s.start_pick();
    assert_eq!((s.picks(), s.armed), (true, false));
}

/// A mode that takes the presses on the slide: its name, what starts it and whether it is on.
type Mode = (&'static str, fn(&mut EditState), fn(&EditState) -> bool);

const MODES: [Mode; 6] = [
    ("a shape drawn", EditState::start_draw, |s| {
        s.armed && s.line.is_none() && s.drawing.is_none()
    }),
    (
        "a line drawn",
        |s| s.start_line("line"),
        |s| s.armed && s.line.is_some(),
    ),
    (
        "a path drawn",
        |s| s.start_path(PathTool::Curve),
        |s| s.drawing.is_some(),
    ),
    ("a place asked for", EditState::start_pick, EditState::picks),
    ("a crop", EditState::start_crop, EditState::crops),
    (
        "points edited",
        |s| assert!(s.start_points()),
        |s| s.points.is_some(),
    ),
];

#[test]
fn a_mode_started_ends_the_one_that_was_on() {
    for (first, start_first, _) in MODES {
        for (second, start_second, _) in MODES {
            let mut s = EditState {
                selected: keys(&["p"]),
                ..Default::default()
            };
            start_first(&mut s);
            start_second(&mut s);
            let on = MODES.iter().filter(|(_, _, is_on)| is_on(&s));
            let on: Vec<_> = on.map(|(name, _, _)| *name).collect();
            assert_eq!(on, [second], "{second} after {first}");
            assert_eq!(s.selected, keys(&["p"]), "{second} after {first}");
        }
    }
}

/// A secondary press at `at` on `slide`, landing where the slide says.
fn context(s: &mut EditState, slide: &Boxes, at: (f64, f64)) -> Vec<Intent> {
    let target = slide.target(at.0, at.1, 1.0);
    s.context_press(slide, target, at)
}

#[test]
fn a_secondary_press_selects_an_element_outside_the_selection_alone() {
    let slide = boxes();
    let mut s = EditState {
        selected: vec![key("t")],
        ..Default::default()
    };
    assert_eq!(
        context(&mut s, &slide, (210.0, 10.0)),
        vec![Intent::Select(vec![key("p")])]
    );
    assert_eq!(s.selected, vec![key("p")]);
    assert!(s.drag.is_none());
}

#[test]
fn a_secondary_press_on_an_element_selected_keeps_the_selection() {
    let slide = boxes();
    let mut s = EditState {
        selected: vec![key("t"), key("p")],
        ..Default::default()
    };
    assert!(context(&mut s, &slide, (10.0, 10.0)).is_empty());
    assert_eq!(s.selected, vec![key("t"), key("p")]);
    assert!(s.drag.is_none());
}

#[test]
fn a_secondary_press_where_no_element_is_clears_the_selection() {
    let slide = boxes();
    let mut s = EditState {
        selected: vec![key("t")],
        ..Default::default()
    };
    assert_eq!(
        context(&mut s, &slide, (500.0, 500.0)),
        vec![Intent::Select(Vec::new())]
    );
    assert!(s.selected.is_empty());
}

#[test]
fn a_secondary_press_selects_a_group_before_its_member() {
    let slide = boxes();
    let mut s = EditState::default();
    context(&mut s, &slide, (15.0, 115.0));
    assert_eq!(s.selected, vec![key("g")]);
    // On a member of the group selected it keeps the group, where a primary press steps in.
    assert!(context(&mut s, &slide, (15.0, 115.0)).is_empty());
    assert_eq!(s.selected, vec![key("g")]);
    press(&mut s, &slide, (15.0, 115.0), Modifiers::NONE);
    assert_eq!(s.selected, vec![key("g.1")]);
}

#[test]
fn a_secondary_press_inside_the_words_edited_keeps_them_edited() {
    let slide = boxes();
    let caret = TextPos::new(0, 3);
    let mut s = EditState {
        selected: vec![key("t")],
        editing: Some(Words::at(key("t"), None, caret)),
        ..Default::default()
    };
    assert!(context(&mut s, &slide, (50.0, 20.0)).is_empty());
    let words = s.editing.as_ref().expect("still editing");
    assert_eq!(words.anchor, caret);
    assert_eq!(words.cursor, Cursor::from(caret));
    assert_eq!(s.selected, vec![key("t")]);
    // Outside the element it leaves the words and selects what it landed on.
    let out = context(&mut s, &slide, (210.0, 10.0));
    assert!(s.editing.is_none());
    assert_eq!(s.selected, vec![key("p")]);
    assert_eq!(out.first(), Some(&Intent::Select(vec![key("p")])));
    assert!(out.contains(&Intent::Text(None)));
}

/// A grid of 10 px with its lines through (0, 0).
fn ten() -> Grid {
    Grid {
        origin: (0.0, 0.0),
        spacing: (10.0, 10.0),
    }
}

#[test]
fn on_the_grid_a_drag_puts_the_top_left_corner_on_the_nearest_grid_point() {
    let boxes = boxes();
    let mut s = EditState {
        grid: Some(ten()),
        ..EditState::default()
    };
    press(&mut s, &boxes, (210.0, 10.0), Modifiers::NONE);
    // The box at (200, 0) dragged by (7, 13) stands at (207, 13): the nearest point is (210, 10).
    assert_eq!(
        s.dragged(&boxes, (217.0, 23.0), 1.0, false),
        Some(Dragged::Maps(vec![(
            key("p"),
            Affine::translate(10.0, 10.0)
        )]))
    );
    assert_eq!(
        release(&mut s, &boxes, (217.0, 23.0)),
        Some(Intent::Move {
            keys: keys(&["p"]),
            dx: 10.0,
            dy: 10.0
        })
    );
    // A drag that ends nearer the point it started on moves nothing.
    press(&mut s, &boxes, (210.0, 10.0), Modifiers::NONE);
    assert_eq!(release(&mut s, &boxes, (213.0, 12.0)), None);
}

#[test]
fn on_the_grid_a_copy_lands_where_the_pointer_put_it() {
    let boxes = boxes();
    let mut s = EditState {
        grid: Some(ten()),
        ..EditState::default()
    };
    let alt = Modifiers {
        alt: true,
        ..Modifiers::NONE
    };
    press(&mut s, &boxes, (210.0, 10.0), alt);
    assert_eq!(
        s.release_with(&boxes, (217.0, 23.0), 1.0, alt),
        Some(Intent::Copy {
            keys: keys(&["p"]),
            dx: 7.0,
            dy: 13.0
        })
    );
}

#[test]
fn on_the_grid_an_arrow_takes_the_leading_edge_to_the_next_line() {
    let boxes = Boxes(vec![element("q", "q", Rect::new(3.0, 4.0, 15.0, 15.0))]);
    let mut s = EditState {
        grid: Some(ten()),
        ..EditState::default()
    };
    press(&mut s, &boxes, (5.0, 5.0), Modifiers::NONE);
    release(&mut s, &boxes, (5.0, 5.0));
    // Each press comes in a frame of its own, over the element drawn where it stood.
    let mut now = 0.0;
    let mut step = |s: &mut EditState, k: Key| {
        now += 1.0;
        s.nudge.at(1.0, now);
        s.event(&pressed(k, Modifiers::NONE), &boxes, no_text)
            .into_iter()
            .find_map(|i| match i {
                Intent::Move { dx, dy, .. } => Some((dx, dy)),
                _ => None,
            })
    };
    // The right edge at 18 goes to 20, the left edge at 3 to 0, the bottom at 19 to 20.
    assert_eq!(step(&mut s, Key::ArrowRight), Some((2.0, 0.0)));
    assert_eq!(step(&mut s, Key::ArrowLeft), Some((-3.0, 0.0)));
    assert_eq!(step(&mut s, Key::ArrowDown), Some((0.0, 1.0)));
}

#[test]
fn on_the_grid_the_pressed_element_snaps_and_the_others_follow() {
    let boxes = boxes();
    let mut s = EditState {
        grid: Some(ten()),
        selected: keys(&["t", "p"]),
        ..EditState::default()
    };
    // The press on p, the second selected: p's corner (200, 0) + (7, 13) goes to (210, 10).
    press(&mut s, &boxes, (210.0, 10.0), Modifiers::NONE);
    assert_eq!(
        release(&mut s, &boxes, (217.0, 23.0)),
        Some(Intent::Move {
            keys: keys(&["t", "p"]),
            dx: 10.0,
            dy: 10.0
        })
    );
}

#[test]
fn a_press_on_a_guide_where_no_element_is_drags_the_guide() {
    let boxes = boxes();
    let mut s = EditState {
        guides: vec![Guide {
            horizontal: true,
            at: 300.0,
        }],
        scale: 1.0,
        ..EditState::default()
    };
    // Three px from the line, within the reach, on no element.
    press(&mut s, &boxes, (500.0, 303.0), Modifiers::NONE);
    assert_eq!(
        release(&mut s, &boxes, (500.0, 340.0)),
        Some(Intent::MoveGuide {
            index: 0,
            at: 340.0
        })
    );
    // Ten px away, the press is the slide's.
    press(&mut s, &boxes, (500.0, 310.0), Modifiers::NONE);
    assert_ne!(
        release(&mut s, &boxes, (500.0, 340.0)),
        Some(Intent::MoveGuide {
            index: 0,
            at: 340.0
        })
    );
}

#[test]
fn a_move_within_reach_of_another_top_is_pulled_onto_it_and_the_grid_keeps_the_other_axis() {
    let boxes = Boxes(vec![
        element("a", "a", Rect::new(0.0, 0.0, 100.0, 50.0)),
        element("b", "b", Rect::new(300.0, 200.0, 100.0, 60.0)),
    ]);
    let mut s = EditState {
        grid: Some(ten()),
        smart: true,
        scale: 1.0,
        size: (1000.0, 600.0),
        ..EditState::default()
    };
    press(&mut s, &boxes, (10.0, 10.0), Modifiers::NONE);
    // a's top at 196, four screen points short of b's: pulled to 200; x on the grid at 10.
    let lines = s.smart_lines(&boxes, (17.0, 206.0), Modifiers::NONE);
    assert_eq!(
        lines,
        vec![SmartLine {
            horizontal: true,
            at: 200.0,
            from: 10.0 - SMART_OVERHANG,
            to: 400.0 + SMART_OVERHANG,
        }]
    );
    assert_eq!(
        release(&mut s, &boxes, (17.0, 206.0)),
        Some(Intent::Move {
            keys: keys(&["a"]),
            dx: 10.0,
            dy: 200.0
        })
    );
    // Off, and with the grid off, it lands where the pointer put it.
    s.smart = false;
    s.grid = None;
    press(&mut s, &boxes, (10.0, 10.0), Modifiers::NONE);
    assert_eq!(
        release(&mut s, &boxes, (17.0, 206.0)),
        Some(Intent::Move {
            keys: keys(&["a"]),
            dx: 7.0,
            dy: 196.0
        })
    );
}

/// In words mode a press selects no element and starts no drag that moves one: on an element
/// that draws no body nothing is entered, and on nothing nothing happens.
#[test]
fn in_words_mode_a_press_selects_nothing_and_a_drag_moves_nothing() {
    let slide = boxes();
    let mut s = EditState::default();
    for at in [(50.0, 20.0), (220.0, 20.0), (20.0, 120.0), (500.0, 500.0)] {
        let target = slide.target(at.0, at.1, 1.0);
        assert_eq!(s.words_press(&slide, target, at, Modifiers::NONE), vec![]);
        assert!(s.selected.is_empty());
        assert_eq!(s.drag, None);
        assert_eq!(release(&mut s, &slide, (at.0 + 30.0, at.1 + 30.0)), None);
    }
    let target = slide.target(50.0, 20.0, 1.0);
    assert_eq!(
        s.words_press(&slide, target, (50.0, 20.0), Modifiers::SHIFT),
        vec![]
    );
    assert!(s.selected.is_empty());
}

/// Outside words no key acts in words mode: there is no element to select, nudge, size, turn,
/// walk to or delete, and nothing typed is written.
#[test]
fn in_words_mode_no_key_acts_outside_words() {
    let slide = boxes();
    let mut s = EditState::default();
    let events = [
        pressed(Key::Tab, Modifiers::NONE),
        pressed(Key::Tab, Modifiers::SHIFT),
        pressed(Key::A, Modifiers::COMMAND),
        pressed(Key::Enter, Modifiers::NONE),
        pressed(Key::Escape, Modifiers::NONE),
        pressed(Key::Delete, Modifiers::NONE),
        pressed(Key::Backspace, Modifiers::NONE),
        pressed(Key::ArrowLeft, Modifiers::NONE),
        pressed(Key::ArrowRight, Modifiers::SHIFT),
        pressed(Key::ArrowUp, Modifiers::ALT),
        Event::Text("x".to_owned()),
    ];
    for event in &events {
        assert_eq!(s.words_event(event, &slide, no_text), vec![], "{event:?}");
    }
    assert!(s.selected.is_empty());
    assert_eq!(s.editing, None);
    assert_eq!(s.unsettled().count(), 0);
}

/// Entered words are left in words mode by a press outside their element, handing back the
/// words no longer edited and nothing about the element.
#[test]
fn in_words_mode_a_press_outside_the_words_leaves_them_and_selects_nothing() {
    let slide = boxes();
    let mut s = EditState {
        editing: Some(Words::at(key("t"), None, TextPos::new(0, 0))),
        ..EditState::default()
    };
    let target = slide.target(220.0, 20.0, 1.0);
    let out = s.words_press(&slide, target, (220.0, 20.0), Modifiers::NONE);
    assert_eq!(out, vec![Intent::Text(None)]);
    assert!(s.selected.is_empty());
    assert_eq!(s.editing, None);
}

/// The presses of one frame on the grid go on from where those before them put the elements,
/// which the slide drawn does not show yet.
#[test]
fn on_the_grid_each_press_of_a_frame_goes_to_the_line_after_the_one_before() {
    // Its right edge stands 7 px short of a line.
    let slide = Boxes(vec![element("t", "t", Rect::new(3.0, 0.0, 100.0, 40.0))]);
    let right = pressed(Key::ArrowRight, Modifiers::NONE);
    let mut s = EditState {
        grid: Some(ten()),
        selected: keys(&["t"]),
        ..Default::default()
    };
    let moved = |s: &mut EditState| match s.event(&right, &slide, no_text).as_slice() {
        [Intent::Move { dx, .. }] => *dx,
        other => panic!("{other:?}"),
    };
    s.nudge.at(1.0, 0.0);
    assert_eq!([moved(&mut s), moved(&mut s)], [7.0, 10.0]);
    // A frame of its own starts from where the slide draws them.
    s.nudge.at(1.0, 1.0);
    assert_eq!(moved(&mut s), 7.0);
}

#[test]
fn a_key_held_asks_one_move_one_size_or_one_turn_of_the_same_elements() {
    let shift = |names: &[&str], dx, dy| Intent::Move {
        keys: keys(names),
        dx,
        dy,
    };
    let mut intent = shift(&["t"], 1.0, 0.0);
    assert!(intent.runs_on(&shift(&["t"], 2.0, -1.0)));
    assert_eq!(intent, shift(&["t"], 3.0, -1.0));
    assert!(!intent.runs_on(&shift(&["p"], 1.0, 0.0)), "another element");
    let turn = |by| Intent::Turn {
        keys: keys(&["t"]),
        by,
    };
    assert!(!intent.runs_on(&turn(15.0)), "another key");
    let mut intent = turn(15.0);
    assert!(intent.runs_on(&turn(15.0)));
    assert_eq!(intent, turn(30.0));
    let wider = |x| Intent::Scale {
        keys: keys(&["t"]),
        x,
        y: 1.0,
    };
    let mut intent = wider(1.5);
    assert!(intent.runs_on(&wider(1.5)));
    assert_eq!(intent, wider(2.25));
}

/// A build that names the page's elements by other keys, drawing them where they were: what the
/// state names goes on under the new keys, and an element the owner has no new key for keeps its
/// own.
#[test]
fn elements_named_by_other_keys_stay_selected_edited_and_dragged() {
    let run = TextSpan::between(TextPos::new(0, 0), TextPos::new(0, 3));
    let mut s = EditState {
        selected: keys(&["slide3/0", "slide3/1", "slide30/0"]),
        editing: Some(Words::at(key("slide3/0"), None, TextPos::new(0, 2))),
        linked: vec![LinkedText {
            key: key("slide3/0"),
            cell: None,
            range: run,
            kind: LinkKind::Computed,
            label: String::from("7"),
        }],
        changed: vec![ChangedText {
            key: key("slide3/1"),
            cell: None,
            range: run,
            label: String::from("changed"),
        }],
        locked: keys(&["slide3/1"]),
        drag: Some(Drag::Move {
            keys: keys(&["slide3/0", "slide30/0"]),
            from: (0.0, 0.0),
            still: Still::TakesOut(key("slide3/1")),
        }),
        ..EditState::default()
    };
    let typed = |k: &str, text: &str| Intent::Replace {
        key: key(k),
        cell: None,
        range: run,
        text: text.to_owned(),
        steps: None,
    };
    let first = s.queued(vec![typed("slide3/0", "a"), typed("slide3/0", "b")]);
    assert_eq!(first, vec![typed("slide3/0", "a")]);
    s.rename(|k| {
        let rest = k.as_str().strip_prefix("slide3/")?;
        NodeKey::new(format!("plan/{rest}")).ok()
    });
    assert_eq!(s.selected, keys(&["plan/0", "plan/1", "slide30/0"]));
    let words = s.editing.as_ref().expect("the words still edited");
    assert_eq!(words.key, key("plan/0"));
    assert_eq!(words.cursor.pos, TextPos::new(0, 2));
    assert_eq!(s.linked[0].key, key("plan/0"));
    assert_eq!(s.changed[0].key, key("plan/1"));
    assert_eq!(s.locked, keys(&["plan/1"]));
    assert_eq!(
        s.drag,
        Some(Drag::Move {
            keys: keys(&["plan/0", "slide30/0"]),
            from: (0.0, 0.0),
            still: Still::TakesOut(key("plan/1")),
        })
    );
    // The edit waiting behind the one handed out is asked of the element under its new key.
    assert_eq!(s.settle(Settled::Built), Some(typed("plan/0", "b")));
}

#[test]
fn a_key_the_owner_takes_settles_the_words_and_is_not_read_by_them() {
    let slide = boxes();
    let mut s = EditState {
        editing: Some(Words::at(key("a"), None, TextPos::default())),
        ..EditState::default()
    };
    let tab_is_the_owners =
        |_: &Words, _: Option<&Placed<'_>>, k: Key, m: Modifiers| k == Key::Tab && m.is_none();

    let enter = pressed(Key::Enter, Modifiers::NONE);
    assert!(
        s.owner_key(&tab_is_the_owners, &enter, &[], &slide)
            .is_none()
    );
    let typed = Event::Text("a".to_owned());
    assert!(
        s.owner_key(&tab_is_the_owners, &typed, &[], &slide)
            .is_none()
    );
    assert!(
        s.unsettled().next().is_none(),
        "a key not taken writes nothing"
    );

    // The composition the key ends is written before the owner is handed the key.
    if let Some(words) = &mut s.editing {
        words.event(
            &Event::Ime(ImeEvent::Preedit {
                text: "가".to_owned(),
                active_range_chars: None,
            }),
            None,
            &[],
        );
    }
    let tab = pressed(Key::Tab, Modifiers::NONE);
    let after = [Event::PointerMoved(Pos2::ZERO), typed.clone()];
    let (owners, settled) = s
        .owner_key(&tab_is_the_owners, &tab, &after, &slide)
        .unwrap();
    assert_eq!((owners.key, owners.modifiers), (Key::Tab, Modifiers::NONE));
    assert_eq!(owners.rest, [typed], "the pointer is read apart from it");
    assert!(matches!(
        settled.as_slice(),
        [Intent::Replace { text, .. }] if text == "가"
    ));
    let words = s.editing.as_ref().unwrap();
    assert!(words.composition.is_none(), "the words are still edited");

    s.editing = None;
    assert!(
        s.owner_key(&tab_is_the_owners, &tab, &[], &slide).is_none(),
        "outside words every key is the canvas's"
    );
}

/// The words of `t`, of a shape that states none yet, with what is between `anchor` and `caret`
/// selected.
fn words_of_t(anchor: TextPos, caret: TextPos) -> EditState {
    let mut words = Words::at(key("t"), None, anchor);
    words.bare = true;
    words.select(anchor, caret);
    EditState {
        editing: Some(words),
        ..EditState::default()
    }
}

/// The selection's other end and the caret.
fn held(s: &EditState) -> (TextPos, TextPos) {
    let words = s.editing.as_ref().expect("words are edited");
    (words.anchor, words.cursor.pos)
}

fn typed(s: &mut EditState, letter: &str) -> Vec<Intent> {
    s.event(&Event::Text(letter.to_owned()), &boxes(), no_text)
}

/// `letter` written over `range` of the words of `t`.
fn written(range: TextSpan, letter: &str) -> Intent {
    Intent::Replace {
        key: key("t"),
        cell: None,
        range,
        text: letter.to_owned(),
        steps: None,
    }
}

/// A letter typed over selected words and refused: the words are selected again, the caret at
/// the end it stood at, and a letter typed before the answer came is typed over them in its turn.
#[test]
fn a_refused_letter_leaves_selected_what_was_selected_before_it() {
    let (start, end) = (TextPos::new(0, 2), TextPos::new(0, 6));
    let over = TextSpan::between(start, end);
    for (anchor, caret) in [(start, end), (end, start)] {
        let mut s = words_of_t(anchor, caret);
        assert_eq!(typed(&mut s, "a"), [written(over, "a")]);
        assert_eq!(typed(&mut s, "b"), []);
        assert_eq!(held(&s), (TextPos::new(0, 4), TextPos::new(0, 4)));
        assert_eq!(s.settle(Settled::Refused), Some(written(over, "b")));
        assert_eq!(held(&s), (TextPos::new(0, 3), TextPos::new(0, 3)));
        assert_eq!(s.settle(Settled::Refused), None);
        assert_eq!(held(&s), (anchor, caret));
        // One that is made leaves the caret after it and nothing selected.
        assert_eq!(typed(&mut s, "c"), [written(over, "c")]);
        assert_eq!(s.settle(Settled::Built), None);
        assert_eq!(held(&s), (TextPos::new(0, 3), TextPos::new(0, 3)));
    }
}

/// An edit past the ones that may wait is not made, so what was selected before it stays selected.
#[test]
fn an_edit_past_the_limit_leaves_the_selection_as_it_was() {
    let start = TextPos::new(0, 0);
    let mut s = words_of_t(start, start);
    for _ in 0..UNSETTLED_LIMIT {
        typed(&mut s, "a");
    }
    let end = TextPos::new(0, UNSETTLED_LIMIT);
    assert_eq!(held(&s), (end, end));
    if let Some(words) = &mut s.editing {
        words.select(end, TextPos::new(0, 3));
    }
    assert_eq!(typed(&mut s, "b"), []);
    assert_eq!(s.unsettled().count(), UNSETTLED_LIMIT);
    assert_eq!(held(&s), (end, TextPos::new(0, 3)));
}

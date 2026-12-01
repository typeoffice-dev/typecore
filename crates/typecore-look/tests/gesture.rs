//! The readers that tell a press, a long press, a double press and a swipe apart change their
//! answer exactly at the times and distances of the touch tokens.

use egui::{Event, Pos2, Rect, TouchDeviceId, TouchId, TouchPhase, pos2, vec2};
use typecore_look::gesture::{DoublePressReader, Swipe};
use typecore_look::tokens::touch::{
    DOUBLE_PRESS, DOUBLE_PRESS_REACH, EDGE, LONG_PRESS, SWIPE, SWIPE_RATIO,
};

fn touch(id: u64, phase: TouchPhase, pos: Pos2) -> Event {
    Event::Touch {
        device_id: TouchDeviceId(1),
        id: TouchId(id),
        phase,
        pos,
        force: None,
    }
}

fn screen() -> Rect {
    Rect::from_min_size(pos2(0.0, 0.0), vec2(1024.0, 768.0))
}

/// A press held `first` seconds, then after `rest` seconds a second held `second` seconds and
/// lifted `apart` points from where the first was: whether the second's lift ends a double press.
fn double(first: f64, rest: f64, second: f64, apart: f32) -> bool {
    let mut r = DoublePressReader::default();
    let at = pos2(500.0, 400.0);
    let again = at + vec2(apart, 0.0);
    r.read(&[touch(1, TouchPhase::Start, at)], 0.0, screen());
    r.read(&[touch(1, TouchPhase::End, at)], first, screen());
    r.read(
        &[touch(2, TouchPhase::Start, again)],
        first + rest,
        screen(),
    );
    r.read(
        &[touch(2, TouchPhase::End, again)],
        first + rest + second,
        screen(),
    )
}

#[test]
fn the_readers_change_their_answer_at_the_table_s_values() {
    let at = pos2(500.0, 400.0);
    let far = SWIPE;
    assert!(Swipe::of(at, at + vec2(-far, 0.0), screen()).is_some());
    assert!(Swipe::of(at, at + vec2(-far + 0.5, 0.0), screen()).is_none());
    assert!(Swipe::of(at, at + vec2(far, far / SWIPE_RATIO), screen()).is_some());
    assert!(Swipe::of(at, at + vec2(far, far / SWIPE_RATIO + 0.5), screen()).is_none());
    assert!(Swipe::of(pos2(EDGE + 1.0, 400.0), pos2(200.0, 400.0), screen()).is_some());
    assert!(Swipe::of(pos2(EDGE - 1.0, 400.0), pos2(200.0, 400.0), screen()).is_none());

    let reach = DOUBLE_PRESS_REACH;
    assert!(double(0.05, 0.05, 0.05, reach - 0.5));
    assert!(!double(0.05, 0.05, 0.05, reach + 0.5));
    assert!(double(0.05, DOUBLE_PRESS - 0.1, 0.05, 0.0));
    assert!(!double(0.05, DOUBLE_PRESS, 0.05, 0.0));
    assert!(double(LONG_PRESS - 0.01, 0.05, 0.05, 0.0));
    assert!(
        !double(LONG_PRESS, 0.05, 0.05, 0.0),
        "a press held a long press's time starts no double press"
    );
}

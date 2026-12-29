//! A window that was moved, on macOS. The place a window is kept at is read in its frames
//! (`typecore_app::window_place`), and a move draws none: the system pulls a window by its title
//! bar without the app, and another app may put it elsewhere. An observer of
//! `NSWindowDidMoveNotification` notes the move and wakes the app shortly after, and each window
//! draws a frame ([`take`]), so the app ended right after a move opens its next window where this
//! one was left (viewer.md 「창 크기와 위치」).
//!
//! One of the modules of the crate with `unsafe` (`lib.rs` names them): it installs the observer
//! and does nothing else.

use std::mem;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use block2::RcBlock;
use eframe::egui::{Context, ViewportId};
use objc2_app_kit::NSWindowDidMoveNotification;
use objc2_foundation::{NSNotification, NSNotificationCenter};

/// How long after a move the app is woken. A window pulled over the screen tells of many moves a
/// second; the frame that follows the last of them is the one that counts.
const WAKE_AFTER: Duration = Duration::from_millis(100);

/// Whether a window was moved since the app last asked.
static MOVED: AtomicBool = AtomicBool::new(false);

/// Starts noting the moves of the app's windows, waking `ctx`'s app after each, for as long as the
/// app runs.
pub fn install(ctx: &Context) {
    let ctx = ctx.clone();
    let noted = RcBlock::new(move |_: NonNull<NSNotification>| {
        MOVED.store(true, Ordering::Relaxed);
        ctx.request_repaint_after_for(WAKE_AFTER, ViewportId::ROOT);
    });
    // SAFETY: the name is AppKit's own constant, no object and no queue are given, and AppKit posts
    // the notification on the main thread, where the block runs at once; what the block holds (an
    // egui `Context`) and touches (an atomic flag) may be used from any thread.
    let observer = unsafe {
        NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
            Some(NSWindowDidMoveNotification),
            None,
            None,
            &noted,
        )
    };
    // The observer stays until the app ends: it is removed only when given back, which nothing does.
    mem::forget(observer);
}

/// Whether a window was moved since the last call.
pub fn take() -> bool {
    MOVED.swap(false, Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::sync::mpsc;

    /// A move the system tells of is noted once and wakes the first window, whose logic asks a
    /// frame of every window.
    #[test]
    fn a_moved_window_is_noted_once_and_wakes_the_app() {
        let ctx = Context::default();
        let (tell, told) = mpsc::channel();
        ctx.set_request_repaint_callback(move |asked| {
            let _ = tell.send((asked.viewport_id, asked.delay));
        });
        install(&ctx);
        assert!(!take(), "nothing was moved yet");
        // SAFETY: the name is AppKit's own constant, and no object is given, which the observer
        // does not read.
        unsafe {
            NSNotificationCenter::defaultCenter()
                .postNotificationName_object(NSWindowDidMoveNotification, None);
        }
        assert!(take());
        assert!(!take(), "a move is noted once");
        assert_eq!(told.try_recv(), Ok((ViewportId::ROOT, WAKE_AFTER)));
    }
}

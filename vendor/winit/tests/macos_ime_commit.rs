//! The macOS view's answers to the input method around a commit, driven through the
//! `NSTextInputClient` calls an input method makes and a key press, with no input method of
//! the system composing: a second `insertText` after a commit is not committed again, and a
//! key whose `doCommandBySelector` comes after a commit reaches the application.
//!
//! AppKit runs on the main thread, so this test has no harness: `main` runs the event loop.
//! It opens one hidden window and does not make the application active.

#[cfg(target_os = "macos")]
fn main() {
    macos::run();
}

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
mod macos {
    use std::ffi::c_void;
    use std::ptr::NonNull;

    use objc2::msg_send;
    use objc2::runtime::AnyObject;
    use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType};
    use objc2_foundation::{NSPoint, NSRange, NSString};
    use rwh_06::{HasWindowHandle, RawWindowHandle};
    use winit::application::ApplicationHandler;
    use winit::event::{ElementState, Ime, WindowEvent};
    use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
    use winit::keyboard::Key;
    use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
    use winit::window::{Window, WindowId};

    /// The parts of the run: the events each received, by the part they arrived in.
    #[derive(Default)]
    struct Run {
        window: Option<Window>,
        view: Option<NonNull<c_void>>,
        part: usize,
        turns: usize,
        commits: [Vec<String>; 2],
        presses: [Vec<Key>; 2],
    }

    fn view(run: &Run) -> &AnyObject {
        let view = run.view.expect("the window's view");
        // SAFETY: the pointer is the NSView of the window the run holds.
        unsafe { view.cast::<AnyObject>().as_ref() }
    }

    fn mark(view: &AnyObject, text: &str) {
        let text = NSString::from_str(text);
        let selected = NSRange::new(text.length(), 0);
        let replaced = NSRange::new(usize::MAX, 0);
        // SAFETY: the view answers NSTextInputClient; the arguments are the protocol's.
        let _: () = unsafe {
            msg_send![view, setMarkedText: &*text, selectedRange: selected, replacementRange: replaced]
        };
    }

    fn insert(view: &AnyObject, text: &str) {
        let text = NSString::from_str(text);
        let replaced = NSRange::new(usize::MAX, 0);
        // SAFETY: as in `mark`.
        let _: () = unsafe { msg_send![view, insertText: &*text, replacementRange: replaced] };
    }

    /// ⌘Z pressed in the view.
    fn command_z(view: &AnyObject) {
        let z = NSString::from_str("z");
        // SAFETY: a key event built from its documented fields; key code 6 is Z.
        let event = unsafe {
            NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
                NSEventType::KeyDown,
                NSPoint::new(0.0, 0.0),
                NSEventModifierFlags::NSEventModifierFlagCommand,
                0.0,
                0,
                None,
                &z,
                &z,
                false,
                6,
            )
        }
        .expect("a key event");
        // SAFETY: the view is an NSResponder.
        let _: () = unsafe { msg_send![view, keyDown: &*event] };
    }

    impl ApplicationHandler for Run {
        fn resumed(&mut self, event_loop: &ActiveEventLoop) {
            if self.window.is_some() {
                return;
            }
            let window = event_loop
                .create_window(Window::default_attributes().with_visible(false))
                .expect("a window");
            window.set_ime_allowed(true);
            let RawWindowHandle::AppKit(handle) =
                window.window_handle().expect("a window handle").as_raw()
            else {
                panic!("an AppKit window");
            };
            self.view = Some(handle.ns_view);
            self.window = Some(window);
            event_loop.set_control_flow(ControlFlow::Poll);
            // Part 1: a syllable composed and committed, then the space that committed it
            // inserted in the same turn, as the Korean input method sends a space.
            let view = view(self);
            mark(view, "한");
            insert(view, "한");
            insert(view, " ");
        }

        fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
            match event {
                WindowEvent::Ime(Ime::Commit(text)) => self.commits[self.part].push(text),
                WindowEvent::KeyboardInput { event, .. }
                    if event.state == ElementState::Pressed =>
                {
                    self.presses[self.part].push(event.logical_key)
                }
                _ => {}
            }
        }

        fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
            self.turns += 1;
            if self.turns == 3 {
                // Part 2: a syllable committed, then ⌘Z, whose command comes after the commit.
                self.part = 1;
                let view = view(self);
                mark(view, "하");
                insert(view, "하");
                command_z(view);
            }
            if self.turns == 6 {
                event_loop.exit();
            }
        }
    }

    pub fn run() {
        let event_loop = EventLoop::builder()
            .with_activation_policy(ActivationPolicy::Prohibited)
            .with_activate_ignoring_other_apps(false)
            .with_default_menu(false)
            .build()
            .expect("an event loop");
        let mut run = Run::default();
        event_loop.run_app(&mut run).expect("the event loop runs");
        println!("commits {:?}, presses {:?}", run.commits, run.presses);
        assert_eq!(
            run.commits[0],
            ["한"],
            "the space inserted after the commit is not committed again"
        );
        assert_eq!(run.commits[1], ["하"], "the syllable is committed");
        assert!(
            run.presses[1]
                .iter()
                .any(|k| matches!(k, Key::Character(c) if c.as_str() == "z")),
            "⌘Z after the commit reaches the application: {:?}",
            run.presses[1]
        );
        println!("test macos_ime_commit ... ok");
    }
}

//! The macOS view's answers to the input method once the application publishes the text
//! around the caret, driven through the `NSTextInputClient` calls the accent picker of a held
//! letter key makes (measured on macOS 26 with the ABC layout): the selection and the text
//! are answered from what was published, an accent inserted over the letter before the caret
//! is a commit with the characters it replaces kept beside it, an accent an arrow key picks
//! composes over the letter, the key pressed after a pick and a Command chord reach the
//! application, and with nothing published the view answers as it did.
//!
//! The view answers from the published text only under a keyboard layout. Run with an input
//! method as the current input source, the test checks the other half of that rule instead:
//! whatever is published, the view answers as with nothing published.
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

    use core_foundation::base::{CFEqual, CFRelease, CFTypeRef};
    use core_foundation::string::CFStringRef;
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::{msg_send, msg_send_id};
    use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType};
    use objc2_foundation::{NSAttributedString, NSPoint, NSRange, NSString};
    use rwh_06::{HasWindowHandle, RawWindowHandle};
    use winit::application::ApplicationHandler;
    use winit::event::{ElementState, Ime, WindowEvent};
    use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
    use winit::keyboard::Key;
    use winit::platform::macos::{
        ActivationPolicy, EventLoopBuilderExtMacOS, ImeReplacement, ImeSurroundingText,
        WindowExtMacOS,
    };
    use winit::window::{Window, WindowId};

    /// `{NSNotFound, 0}`: no range.
    const NO_RANGE: NSRange = NSRange { location: isize::MAX as usize, length: 0 };

    #[link(name = "Carbon", kind = "framework")]
    extern "C" {
        static kTISPropertyInputSourceType: CFStringRef;
        static kTISTypeKeyboardLayout: CFStringRef;
        fn TISCopyCurrentKeyboardInputSource() -> *mut c_void;
        fn TISGetInputSourceProperty(source: *mut c_void, key: CFStringRef) -> *mut c_void;
    }

    /// Whether the machine's current input source is a keyboard layout.
    fn keyboard_layout_is_current() -> bool {
        // SAFETY: the source copied is checked and released here; its type is a string the
        // source owns, compared before the release.
        unsafe {
            let source = TISCopyCurrentKeyboardInputSource();
            assert!(!source.is_null(), "a current input source");
            let kind = TISGetInputSourceProperty(source, kTISPropertyInputSourceType);
            let layout = !kind.is_null()
                && CFEqual(kind as CFTypeRef, kTISTypeKeyboardLayout as CFTypeRef) != 0;
            CFRelease(source);
            layout
        }
    }

    /// The parts of the run and the input-method events each received.
    #[derive(Default)]
    struct Run {
        window: Option<Window>,
        view: Option<NonNull<c_void>>,
        part: usize,
        turns: usize,
        events: [Vec<Ime>; 4],
        taken: [Vec<ImeReplacement>; 4],
        /// Whether the run is under a keyboard layout.
        layout: bool,
        /// The keys pressed that reached the application.
        presses: Vec<Key>,
    }

    /// The window's view. The run holds the window until the event loop ends, past every use
    /// of the reference.
    fn view_of<'v>(run: &Run) -> &'v AnyObject {
        let view = run.view.expect("the window's view");
        // SAFETY: the pointer is the NSView of the window the run holds.
        unsafe { view.cast::<AnyObject>().as_ref() }
    }

    fn window(run: &Run) -> &Window {
        run.window.as_ref().expect("the window")
    }

    fn publish(run: &Run, text: &str, cursor: usize, anchor: usize) {
        let surrounding = ImeSurroundingText::new(text, cursor, anchor).expect("a text to publish");
        window(run).set_ime_surrounding_text(Some(surrounding));
    }

    fn mark(view: &AnyObject, text: &str, selected: NSRange, replaced: NSRange) {
        let text = NSString::from_str(text);
        // SAFETY: the view answers NSTextInputClient; the arguments are the protocol's.
        let _: () = unsafe {
            msg_send![view, setMarkedText: &*text, selectedRange: selected, replacementRange: replaced]
        };
    }

    fn insert(view: &AnyObject, text: &str, replaced: NSRange) {
        let text = NSString::from_str(text);
        // SAFETY: as in `mark`.
        let _: () = unsafe { msg_send![view, insertText: &*text, replacementRange: replaced] };
    }

    /// The key `code`, which writes `text`, pressed in the view with `flags` held.
    fn press(view: &AnyObject, text: &str, code: u16, flags: NSEventModifierFlags) {
        let text = NSString::from_str(text);
        // SAFETY: a key event built from its documented fields.
        let event = unsafe {
            NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
                NSEventType::KeyDown,
                NSPoint::new(0.0, 0.0),
                flags,
                0.0,
                0,
                None,
                &text,
                &text,
                false,
                code,
            )
        }
        .expect("a key event");
        // SAFETY: the view is an NSResponder.
        let _: () = unsafe { msg_send![view, keyDown: &*event] };
    }

    fn selected(view: &AnyObject) -> NSRange {
        // SAFETY: as in `mark`.
        unsafe { msg_send![view, selectedRange] }
    }

    fn marked(view: &AnyObject) -> NSRange {
        // SAFETY: as in `mark`.
        unsafe { msg_send![view, markedRange] }
    }

    /// The text the view answers for `range`, and the range it says it answered.
    fn substring(view: &AnyObject, range: NSRange) -> Option<(String, NSRange)> {
        let mut actual = NO_RANGE;
        // SAFETY: as in `mark`; the second argument is a range the view writes.
        let text: Option<Retained<NSAttributedString>> = unsafe {
            msg_send_id![view, attributedSubstringForProposedRange: range, actualRange: &mut actual]
        };
        text.map(|text| (text.string().to_string(), actual))
    }

    fn replacement(
        text: &str,
        commit: bool,
        before_chars: usize,
        after_chars: usize,
    ) -> ImeReplacement {
        ImeReplacement { text: text.into(), commit, before_chars, after_chars }
    }

    impl Run {
        fn take(&mut self) {
            let taken = window(self).take_ime_replacements();
            self.taken[self.part].extend(taken);
        }

        /// Part 1: nothing published. The view answers no selection and no text, and text
        /// inserted over a range with nothing marked is not written, as before.
        fn nothing_published(&mut self) {
            let view = view_of(self);
            assert_eq!(selected(view), NO_RANGE);
            assert_eq!(substring(view, NSRange::new(0, 1)), None);
            insert(view, "é", NSRange::new(1, 1));
            self.take();
        }

        /// Part 2: `ge` with the caret after it, the letter held and an accent picked by its
        /// digit: the picker asks the selection, then inserts the accent over the letter.
        fn an_accent_picked_by_its_digit(&mut self) {
            publish(self, "ge", 2, 2);
            let view = view_of(self);
            assert_eq!(selected(view), NSRange::new(2, 0));
            assert_eq!(marked(view), NO_RANGE);
            assert_eq!(substring(view, NSRange::new(1, 1)), Some(("e".into(), NSRange::new(1, 1))));
            assert_eq!(substring(view, NSRange::new(1, 9)), Some(("e".into(), NSRange::new(1, 1))));
            insert(view, "é", NSRange::new(1, 1));
            // The view's text is current before the application publishes again.
            assert_eq!(selected(view), NSRange::new(2, 0));
            assert_eq!(
                substring(view, NSRange::new(0, 2)),
                Some(("gé".into(), NSRange::new(0, 2)))
            );
            self.take();
            // A character of two UTF-16 units before the caret is one character replaced.
            publish(self, "a😀", 5, 5);
            let view = view_of(self);
            assert_eq!(selected(view), NSRange::new(3, 0));
            insert(view, "x", NSRange::new(1, 2));
            self.take();
        }

        /// Part 3: `gu` with the caret after it, the letter held and the accents walked with
        /// an arrow key: the first composes over the letter, the next replaces the composing
        /// text, and Return inserts the one shown.
        fn an_accent_walked_to_with_the_arrows(&mut self) {
            publish(self, "gu", 2, 2);
            let view = view_of(self);
            mark(view, "ù", NSRange::new(0, 1), NSRange::new(1, 1));
            assert_eq!(marked(view), NSRange::new(1, 1));
            assert_eq!(selected(view), NSRange::new(1, 1));
            assert_eq!(
                substring(view, NSRange::new(0, 9)),
                Some(("gù".into(), NSRange::new(0, 2)))
            );
            mark(view, "ú", NSRange::new(0, 1), NO_RANGE);
            assert_eq!(marked(view), NSRange::new(1, 1));
            insert(view, "ú", NO_RANGE);
            assert_eq!(marked(view), NO_RANGE);
            assert_eq!(selected(view), NSRange::new(2, 0));
            assert_eq!(
                substring(view, NSRange::new(0, 9)),
                Some(("gú".into(), NSRange::new(0, 2)))
            );
            self.take();
            // With no text published again, nothing waits for the application.
            mark(view, "ì", NSRange::new(0, 1), NSRange::new(1, 1));
            insert(view, "i", NO_RANGE);
            window(self).set_ime_surrounding_text(None);
            self.take();
        }
    }

    impl Run {
        /// Under an input method, text published changes no answer: no selection, no text, an
        /// insert over a range not written and nothing kept for the application.
        fn published_under_an_input_method(&mut self) {
            publish(self, "ge", 2, 2);
            let view = view_of(self);
            assert_eq!(selected(view), NO_RANGE);
            assert_eq!(marked(view), NO_RANGE);
            assert_eq!(substring(view, NSRange::new(1, 1)), None);
            insert(view, "é", NSRange::new(1, 1));
            mark(view, "ù", NSRange::new(0, 1), NSRange::new(1, 1));
            assert_eq!(marked(view), NSRange::new(0, 1));
            assert_eq!(selected(view), NO_RANGE);
            insert(view, "ù", NO_RANGE);
            self.take();
        }

        /// Part 4: an accent picked outside a key press, as the picker sends it, then a key
        /// and a Command chord: both reach the application.
        fn keys_after_a_pick(&mut self) {
            publish(self, "ge", 2, 2);
            let view = view_of(self);
            insert(view, "é", NSRange::new(1, 1));
            self.take();
            // Key codes 7 and 0 are X and A.
            press(view, "x", 7, NSEventModifierFlags::empty());
            press(view, "a", 0, NSEventModifierFlags::NSEventModifierFlagCommand);
        }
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
            self.nothing_published();
        }

        fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
            match event {
                WindowEvent::Ime(ime) => self.events[self.part].push(ime),
                WindowEvent::KeyboardInput { event, .. }
                    if event.state == ElementState::Pressed =>
                {
                    self.presses.push(event.logical_key);
                },
                _ => {},
            }
        }

        fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
            self.turns += 1;
            if !self.layout {
                if self.turns == 3 {
                    self.part = 1;
                    self.published_under_an_input_method();
                }
                if self.turns == 6 {
                    event_loop.exit();
                }
                return;
            }
            if self.turns == 3 {
                self.part = 1;
                self.an_accent_picked_by_its_digit();
            }
            if self.turns == 6 {
                self.part = 2;
                self.an_accent_walked_to_with_the_arrows();
            }
            if self.turns == 9 {
                self.part = 3;
                self.keys_after_a_pick();
            }
            if self.turns == 12 {
                event_loop.exit();
            }
        }
    }

    fn preedit(text: &str) -> Ime {
        let selected = (!text.is_empty()).then_some((0, text.len()));
        Ime::Preedit(text.into(), selected)
    }

    pub fn run() {
        let event_loop = EventLoop::builder()
            .with_activation_policy(ActivationPolicy::Prohibited)
            .build()
            .expect("an event loop");
        let mut run = Run { layout: keyboard_layout_is_current(), ..Run::default() };
        event_loop.run_app(&mut run).expect("the event loop to run");

        assert_eq!(run.events[0], [], "nothing published: the insert over a range is not written");
        assert_eq!(run.taken[0], []);

        if !run.layout {
            assert_eq!(
                run.events[1],
                [Ime::Enabled, preedit("ù"), preedit(""), Ime::Commit("ù".into())],
                "under an input method the insert over a range is not written, and a \
                 composition is sent as with nothing published"
            );
            assert_eq!(run.taken[1], [], "and nothing is kept for the application");
            println!("macos_press_and_hold: checked under an input method");
            return;
        }

        assert_eq!(
            run.events[1],
            [Ime::Enabled, Ime::Commit("é".into()), Ime::Commit("x".into())],
            "an accent inserted over the letter is a commit"
        );
        assert_eq!(
            run.taken[1],
            [replacement("é", true, 1, 0), replacement("x", true, 1, 0)],
            "with the one character before the caret it replaces"
        );

        assert_eq!(
            run.events[2],
            [
                preedit("ù"),
                preedit("ú"),
                preedit(""),
                Ime::Commit("ú".into()),
                preedit("ì"),
                preedit(""),
                Ime::Commit("i".into()),
            ],
            "an accent walked to composes, and Return or Escape commits what stands"
        );
        assert_eq!(
            run.taken[2],
            [replacement("ù", false, 1, 0)],
            "the composition stands over the letter; unpublishing drops what waited"
        );

        assert_eq!(run.taken[3], [replacement("é", true, 1, 0)]);
        let pressed = |text: &str| {
            run.presses.iter().any(|k| matches!(k, Key::Character(c) if c.as_str() == text))
        };
        assert!(
            pressed("x"),
            "the key after a pick reaches the application: {:?} {:?}",
            run.presses,
            run.events[3]
        );
        assert!(pressed("a"), "a Command chord reaches the application: {:?}", run.presses);
        println!("macos_press_and_hold: ok");
    }
}

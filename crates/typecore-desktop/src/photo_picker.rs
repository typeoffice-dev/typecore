//! The system's photo picker on macOS (`PHPickerViewController`, macOS 13 and later): a sheet
//! on the app's window in which the person picks one picture of their photo library. The picker
//! runs outside the app, so the app reads the picture picked and nothing else of the library,
//! and asks for no access to it.
//!
//! [`show`] returns at once and the answer comes later ([`Picked`]): the window keeps drawing
//! while the sheet is up and while the system fetches a picture that is not on the machine.
//!
//! One of the modules of the crate with `unsafe` (`lib.rs` names them): it shows the picker, takes
//! its answer and does nothing else.

use std::cell::RefCell;
use std::sync::mpsc::{Receiver, Sender, channel};

use block2::RcBlock;
use eframe::egui::Context;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, NSObjectProtocol, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send};
use objc2_app_kit::{NSApplication, NSModalResponse, NSWindow};
use objc2_foundation::{NSArray, NSData, NSError, NSItemProvider, NSObject, NSSize, NSString};
use objc2_photos_ui::{
    PHPickerConfiguration, PHPickerConfigurationAssetRepresentationMode, PHPickerFilter,
    PHPickerResult, PHPickerViewController, PHPickerViewControllerDelegate,
};

/// The kinds of picture taken from the library, the first a picture comes in, by the system's
/// type identifier, each with the extension of its files. The picker is asked for forms other
/// apps read, so a photo kept as HEIC comes as JPEG.
const KINDS: [(&str, &str); 6] = [
    ("public.png", "png"),
    ("public.jpeg", "jpg"),
    ("com.compuserve.gif", "gif"),
    ("org.webmproject.webp", "webp"),
    ("public.tiff", "tif"),
    ("com.microsoft.bmp", "bmp"),
];

/// The sheet's size: four columns of the picker's pictures beside its list of albums.
const SHEET: NSSize = NSSize::new(860.0, 600.0);

/// What the person did in the picker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Picked {
    /// They closed it without a picture.
    Cancelled,
    /// They picked a picture: the name of its file and its bytes.
    Picture { name: String, bytes: Vec<u8> },
    /// They picked a picture the system did not give, with its reason where it named one.
    Failed(Option<String>),
}

/// The picker shown. AppKit keeps neither its delegate nor the window it stands on.
struct Sheet {
    window: Retained<NSWindow>,
    parent: Retained<NSWindow>,
    _delegate: Retained<Delegate>,
}

thread_local! {
    /// The picker of the app, on the main thread. Bound: one.
    static SHOWN: RefCell<Option<Sheet>> = const { RefCell::new(None) };
}

/// Whether the system has the picker.
#[must_use]
pub fn available() -> bool {
    AnyClass::get(c"PHPickerViewController").is_some()
}

/// Shows the picker on the app's window in front. Its one answer comes to the receiver, and
/// `ctx` is asked for a frame when it does; a receiver whose sender went without an answer means
/// that the picker closed. `None` when the system has no picker, when one is shown already or
/// when the app has no window to show it on.
#[must_use]
pub fn show(ctx: &Context) -> Option<Receiver<Picked>> {
    let mtm = MainThreadMarker::new()?;
    if !available() || SHOWN.with_borrow(Option::is_some) {
        return None;
    }
    let app = NSApplication::sharedApplication(mtm);
    let parent = app.keyWindow().or_else(|| app.mainWindow())?;

    let (answers, answer) = channel();
    let delegate = Delegate::new(
        Answers {
            answers,
            ctx: ctx.clone(),
        },
        mtm,
    );
    let picker = picker(&delegate, mtm);
    let window = NSWindow::windowWithContentViewController(&picker);
    window.setContentSize(SHEET);
    SHOWN.set(Some(Sheet {
        window: window.clone(),
        parent: parent.clone(),
        _delegate: delegate,
    }));
    // However the sheet ends, what is kept of it goes.
    let ended = RcBlock::new(|_: NSModalResponse| SHOWN.set(None));
    parent.beginSheet_completionHandler(&window, Some(&ended));
    Some(answer)
}

/// The picker of one picture, answering `delegate`.
fn picker(delegate: &Delegate, mtm: MainThreadMarker) -> Retained<PHPickerViewController> {
    // SAFETY: [`show`] found the picker's class, whose configuration and filter came with it in
    // the same version of the system. The selectors are called with the types and on the thread
    // the framework declares for them, and the picker holds its delegate weakly, so a delegate
    // that is gone is not called.
    unsafe {
        let configuration = PHPickerConfiguration::new();
        configuration.setSelectionLimit(1);
        configuration.setFilter(Some(&PHPickerFilter::imagesFilter()));
        configuration.setPreferredAssetRepresentationMode(
            PHPickerConfigurationAssetRepresentationMode::Compatible,
        );
        let picker = PHPickerViewController::initWithConfiguration(
            PHPickerViewController::alloc(mtm),
            &configuration,
        );
        picker.setDelegate(Some(ProtocolObject::from_ref(delegate)));
        picker
    }
}

/// Where the answer of a picker goes, from any thread.
#[derive(Clone)]
struct Answers {
    answers: Sender<Picked>,
    ctx: Context,
}

impl Answers {
    fn give(&self, picked: Picked) {
        // Nothing waits any more when the document it was for was closed.
        if self.answers.send(picked).is_ok() {
            self.ctx.request_repaint();
        }
    }
}

define_class!(
    // SAFETY: `NSObject` asks nothing of the classes made from it, and the class has no `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Answers]
    struct Delegate;

    // SAFETY: the protocol asks nothing beyond being an `NSObject`.
    unsafe impl NSObjectProtocol for Delegate {}

    // SAFETY: the one method of the protocol, with the argument and return types it declares.
    unsafe impl PHPickerViewControllerDelegate for Delegate {
        #[unsafe(method(picker:didFinishPicking:))]
        fn finished(&self, _picker: &PHPickerViewController, results: &NSArray<PHPickerResult>) {
            // The sheet's end lets go of the delegate, which this call still reads.
            let this = self.retain();
            let provider = results.firstObject().map(|result| {
                // SAFETY: the system's own result, whose provider it declares as never null.
                unsafe { result.itemProvider() }
            });
            let sheet = SHOWN.with_borrow(|shown| {
                shown
                    .as_ref()
                    .map(|sheet| (sheet.parent.clone(), sheet.window.clone()))
            });
            if let Some((parent, window)) = sheet {
                parent.endSheet(&window);
            }
            match provider {
                Some(provider) => read(&provider, this.ivars().clone()),
                None => this.ivars().give(Picked::Cancelled),
            }
        }
    }
);

impl Delegate {
    fn new(answers: Answers, mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(answers);
        // SAFETY: `init` of `NSObject`, with the type it declares.
        unsafe { msg_send![super(this), init] }
    }
}

/// Reads the picture `provider` holds and gives it to `answers`, from the thread the system
/// reads it on.
fn read(provider: &NSItemProvider, answers: Answers) {
    let kind = KINDS.iter().find_map(|(identifier, extension)| {
        let identifier = NSString::from_str(identifier);
        provider
            .hasItemConformingToTypeIdentifier(&identifier)
            .then_some((identifier, *extension))
    });
    let Some((identifier, extension)) = kind else {
        answers.give(Picked::Failed(None));
        return;
    };
    let suggested = provider.suggestedName().map(|name| name.to_string());
    let name = file_name(suggested.as_deref(), extension);
    let done = RcBlock::new(sendable(move |data: *mut NSData, error: *mut NSError| {
        // SAFETY: the system gives an `NSData` or null, valid for the length of this call.
        let data = unsafe { data.as_ref() };
        // SAFETY: the system gives an `NSError` or null, valid for the length of this call.
        let error = unsafe { error.as_ref() };
        answers.give(match data {
            Some(data) => Picked::Picture {
                name: name.clone(),
                bytes: data.to_vec(),
            },
            None => Picked::Failed(error.map(|e| e.localizedDescription().to_string())),
        });
    }));
    // SAFETY: the block may run on any thread: what it holds is `Send` and `Sync`, which
    // `sendable` asks of it.
    unsafe {
        provider.loadDataRepresentationForTypeIdentifier_completionHandler(&identifier, &done)
    };
}

/// `f`, when it may be called from any thread.
fn sendable<F: Fn(*mut NSData, *mut NSError) + Send + Sync + 'static>(f: F) -> F {
    f
}

/// The name of the file of a picture the library calls `suggested`, with `extension` where the
/// name has not the extension already.
fn file_name(suggested: Option<&str>, extension: &str) -> String {
    let name = suggested
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or("photo");
    let has = name
        .rsplit_once('.')
        .is_some_and(|(_, last)| last.eq_ignore_ascii_case(extension));
    match has {
        true => name.to_owned(),
        false => format!("{name}.{extension}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::Path;
    use std::time::Duration;

    use objc2::AnyThread;
    use objc2_foundation::NSURL;

    /// What a picker answers with once the file at `path` was picked in it, which the library
    /// calls by the file's name without its extension.
    fn read_file(path: &Path) -> Picked {
        let url = NSURL::fileURLWithPath(&NSString::from_str(path.to_str().expect("a name")));
        // SAFETY: the URL is given, as the method asks.
        let provider =
            unsafe { NSItemProvider::initWithContentsOfURL(NSItemProvider::alloc(), Some(&url)) }
                .expect("the file is there");
        let called = path.file_stem().and_then(|stem| stem.to_str());
        provider.setSuggestedName(called.map(NSString::from_str).as_deref());
        let (answers, answer) = channel();
        let ctx = Context::default();
        read(&provider, Answers { answers, ctx });
        answer
            .recv_timeout(Duration::from_secs(30))
            .expect("an answer")
    }

    #[test]
    fn a_picture_picked_comes_with_its_name_and_its_bytes() {
        let dir = tempfile::tempdir().expect("a folder");
        let file = dir.path().join("Beach.png");
        fs::write(&file, b"the picture's bytes").expect("written");
        let expected = Picked::Picture {
            name: "Beach.png".into(),
            bytes: b"the picture's bytes".to_vec(),
        };
        assert_eq!(read_file(&file), expected);
    }

    #[test]
    fn a_file_that_is_no_picture_fails() {
        let dir = tempfile::tempdir().expect("a folder");
        let file = dir.path().join("Notes.txt");
        fs::write(&file, b"words").expect("written");
        assert_eq!(read_file(&file), Picked::Failed(None));
    }

    #[test]
    fn a_picture_is_named_with_the_extension_of_its_form() {
        assert_eq!(file_name(Some("IMG_0001"), "jpg"), "IMG_0001.jpg");
        assert_eq!(file_name(Some("IMG_0001.HEIC"), "jpg"), "IMG_0001.HEIC.jpg");
        assert_eq!(file_name(Some("Beach.PNG"), "png"), "Beach.PNG");
        assert_eq!(file_name(Some("  "), "png"), "photo.png");
        assert_eq!(file_name(None, "gif"), "photo.gif");
    }

    #[test]
    fn a_picker_is_shown_from_the_main_thread_alone() {
        assert!(show(&Context::default()).is_none());
    }
}

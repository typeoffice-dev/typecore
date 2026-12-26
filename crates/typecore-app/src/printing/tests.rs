//! A print from its pages to the shell's answer: what is handed over, what the status line and
//! the bar say, and that one is made at a time.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use egui::Context;
use typecore_apphost::print::Printed;
use typecore_l10n::Message;
use typecore_look::widgets::MessageKind;

use crate::App;
use crate::export::{ExportCause, PageFault};
use crate::keys;
use crate::test_app::test_app;

/// How long a job of these tests may take on a loaded machine.
const PATIENCE: Duration = Duration::from_secs(20);

/// Polls `app` until the pages it makes ended.
fn wait(app: &mut App, ctx: &Context) {
    let since = Instant::now();
    while app.print_progress().is_some() {
        assert!(since.elapsed() < PATIENCE, "the pages were not made");
        std::thread::sleep(Duration::from_millis(2));
        app.poll_print(ctx);
    }
}

/// What the bar says, in words.
fn told(app: &App) -> Option<(MessageKind, String)> {
    let (kind, message) = app.print_bar()?;
    Some((kind, app.l10n.message(&message).to_string()))
}

#[test]
fn a_print_is_made_off_the_ui_thread_and_handed_over_once() {
    let ctx = Context::default();
    let mut app = test_app();
    let (go, held) = mpsc::channel::<()>();
    app.start_print(&ctx, "Report".into(), 3, move |control| {
        assert!(control.step(2), "nobody cancelled it");
        held.recv().expect("the test lets it go on");
        Ok(b"%PDF pages".to_vec())
    });
    assert!(app.is_printing());
    assert!(app.take_print_request().is_none(), "its pages are not made");
    let progress = app
        .print_progress()
        .expect("the status line tells")
        .to_string();
    assert!(progress.ends_with("/3"), "{progress}");

    // Another print asked for meanwhile changes nothing.
    app.start_print(&ctx, "Other".into(), 1, |_| Ok(Vec::new()));
    go.send(()).expect("the job waits");
    wait(&mut app, &ctx);
    let document = app.take_print_request().expect("the document is made");
    assert_eq!(document.title, "Report");
    assert_eq!(document.file_name, "Report.pdf");
    assert_eq!(*document.pdf, *b"%PDF pages");
    assert!(app.take_print_request().is_none(), "it is handed over once");
    assert!(app.is_printing(), "the system's window is up");
    app.answer_print(Printed::Shown);
    assert!(!app.is_printing());
    assert_eq!(told(&app), None, "the system's own window said it all");
}

#[test]
fn the_bar_says_where_a_print_went_when_no_print_window_was_shown() {
    let ctx = Context::default();
    for (printed, kind, key) in [
        (Printed::Opened, MessageKind::Info, "PDF app"),
        (Printed::Saved, MessageKind::Info, "downloaded"),
        (Printed::Failed, MessageKind::Error, "print window"),
    ] {
        let mut app = test_app();
        app.start_print(&ctx, "Report".into(), 1, |_| Ok(b"%PDF".to_vec()));
        wait(&mut app, &ctx);
        app.take_print_request().expect("the document is made");
        app.answer_print(printed);
        let (said, words) = told(&app).expect("the bar says it");
        assert_eq!(said, kind, "{printed:?}");
        assert!(words.contains(key), "{words}");
        if printed != Printed::Failed {
            assert!(words.contains("“Report”"), "{words}");
        }
        assert!(!app.is_printing(), "another may start");
        app.close_print_bar();
        assert_eq!(told(&app), None);
    }
}

#[test]
fn the_bar_says_why_nothing_was_printed_in_the_words_of_a_print() {
    let ctx = Context::default();
    let print = |cause: Option<ExportCause>| {
        let mut app = test_app();
        app.start_print(&ctx, "Report".into(), 1, move |_| match cause {
            Some(cause) => Err(cause),
            None => panic!("the pages' maker ends without an answer"),
        });
        wait(&mut app, &ctx);
        assert!(app.take_print_request().is_none());
        told(&app).expect("the bar says why")
    };
    let words = |app: &App, key| app.l10n.text(key).to_string();
    let app = test_app();
    for (cause, key) in [
        (Some(ExportCause::NoPages), keys::APP_PRINT_CAUSE_NO_PAGES),
        (None, keys::APP_PRINT_CAUSE_INTERRUPTED),
        (Some(ExportCause::Document), keys::APP_PDF_CAUSE_DOCUMENT),
    ] {
        let (kind, said) = print(cause.clone());
        assert_eq!(kind, MessageKind::Error);
        assert!(said.ends_with(&words(&app, key)), "{cause:?}: {said}");
    }
    // The product's sentence names the page.
    let page = ExportCause::Page {
        number: 4,
        fault: PageFault::Content,
    };
    let sentence = words(&app, app.texts().pdf_cause_page);
    assert!(print(Some(page)).1.ends_with(&sentence));

    // A product that cannot start one says so itself.
    let mut app = test_app();
    app.refuse_print(Message::from(keys::APP_PRINT_CAUSE_NO_PAGES));
    let (kind, said) = told(&app).expect("the bar says why");
    assert_eq!(kind, MessageKind::Error);
    assert!(said.ends_with(&words(&app, keys::APP_PRINT_CAUSE_NO_PAGES)));
}

#[test]
fn a_document_let_go_takes_its_print_with_it_but_not_the_systems_window() {
    let ctx = Context::default();
    let mut app = test_app();
    let (told_off, stopped) = mpsc::channel::<bool>();
    let (go, held) = mpsc::channel::<()>();
    app.start_print(&ctx, "Report".into(), 2, move |control| {
        held.recv().expect("the test lets it go on");
        told_off
            .send(control.step(1))
            .expect("the test hears of it");
        Ok(b"%PDF".to_vec())
    });
    app.reset_print();
    assert!(!app.is_printing());
    go.send(()).expect("the job waits");
    assert!(
        !stopped.recv().expect("the job answered"),
        "it was cancelled"
    );
    app.poll_print(&ctx);
    assert!(app.take_print_request().is_none());

    app.start_print(&ctx, "Report".into(), 1, |_| Ok(b"%PDF".to_vec()));
    wait(&mut app, &ctx);
    app.take_print_request().expect("the document is made");
    app.reset_print();
    assert!(app.is_printing(), "the system's window is still up");
    app.answer_print(Printed::Shown);
    assert!(!app.is_printing());
}

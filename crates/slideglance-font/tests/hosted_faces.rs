//! The faces a host supplies as an index answer the families a deck names between the deck's
//! own faces and the app set, are reported with their file, and while a hosted file is on its
//! way the app set is asked for no substitute of its family.

mod common;

use std::sync::Arc;

use sha2::{Digest, Sha256};
use slideglance_font::{
    AppFonts, ArrivingSource, CjkPlatform, DirectorySource, DocumentFontResolver, FontMapping,
    FontReport, FontResolver, FontStep, FontStyle, HostedFace, HostedFonts, PairedTextMeasurer,
    ScriptFontContext, TextMeasurer, deck_resolver, default_font_mapping,
};

/// The fixture that carries Calibri's names over the test outlines.
const CALIBRI: &str = "SlideglanceTest-Shape-Calibri-Regular.ttf";
const SIZE_PT: f64 = 18.0;
const TEXT: &str = "Abxyz zyx";

fn entries(file: &str) -> Vec<HostedFace> {
    HostedFace::from_font_bytes(&Arc::new(common::font(file)), file).expect("the fixture parses")
}

/// An app font set of which only Liberation Sans, the face a family nothing maps ends in,
/// has arrived: the shape of the set in a browser.
fn arriving() -> (ArrivingSource, AppFonts) {
    let source = ArrivingSource::new();
    source.insert(
        "LiberationSans-Regular.ttf",
        Arc::new(common::font("LiberationSans-Regular.ttf")),
    );
    let app = AppFonts::new(source.clone()).expect("the lock reads");
    (source, app)
}

fn width(app: &Arc<AppFonts>, report: &Arc<FontReport>, family: &str) -> f64 {
    let resolver: Box<dyn FontResolver> =
        Box::new(deck_resolver(&[], app, report).expect("no deck faces to parse"));
    let scripts = ScriptFontContext::empty();
    let mapping: FontMapping = default_font_mapping();
    let measurer =
        PairedTextMeasurer::new(resolver.as_ref(), &scripts, &mapping, CjkPlatform::MacOs);
    measurer.measure_text_width(TEXT, SIZE_PT, FontStyle::default(), Some(family), None)
}

/// A family the index carries is measured in the hosted face once its file arrives, as the
/// same file installed on the machine is, and reported with the file's hash.
#[test]
fn a_hosted_family_is_measured_in_the_hosted_face_and_reported_with_its_file() {
    let hosted = Arc::new(HostedFonts::new(entries(CALIBRI)));
    hosted.supply(CALIBRI, Arc::new(common::font(CALIBRI)));
    let app = Arc::new(
        AppFonts::checked(DirectorySource::new(common::app_font_dir()))
            .expect("the app font set reads a face; run scripts/fetch-fonts.py")
            .with_hosted(hosted),
    );
    let report = Arc::new(FontReport::new());
    let hosted_width = width(&app, &report, "Calibri");
    let plain = Arc::new(
        AppFonts::checked(DirectorySource::new(common::app_font_dir())).expect("the set reads"),
    );
    let carlito_width = width(&plain, &Arc::new(FontReport::new()), "Calibri");
    assert_ne!(hosted_width, carlito_width, "the hosted face measures");

    let rows: Vec<_> = report
        .rows()
        .into_iter()
        .filter(|row| row.requested == "Calibri")
        .collect();
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].step, FontStep::Installed);
    let digest: [u8; 32] = Sha256::digest(common::font(CALIBRI)).into();
    assert_eq!(rows[0].file, Some(digest));
    assert!(!report.substituted(), "{:?}", report.rows());
    let record = report.take_installed();
    assert!(record.asked.contains("calibri"), "{:?}", record.asked);
}

/// While the hosted file is on its way nothing is asked of the app set for its family: not the
/// substitute the table names, and the file is the one thing pending. Once the file arrives
/// the family is measured in it and the substitute is still not asked for.
#[test]
fn a_hosted_family_whose_file_is_on_its_way_asks_the_app_set_for_no_substitute() {
    let (source, app) = arriving();
    let hosted = Arc::new(HostedFonts::new(entries(CALIBRI)));
    let app = Arc::new(app.with_hosted(Arc::clone(&hosted)));
    let report = Arc::new(FontReport::new());
    width(&app, &report, "Calibri");
    assert!(
        !app.pending().iter().any(|file| file.starts_with("Carlito")),
        "the substitute was asked for: {:?}",
        app.pending()
    );
    assert_eq!(app.pending_hosted(), vec![CALIBRI]);
    assert!(
        report.take_asked().iter().any(|w| w.file == CALIBRI),
        "the wait is reported"
    );

    hosted.supply(CALIBRI, Arc::new(common::font(CALIBRI)));
    let report = Arc::new(FontReport::new());
    width(&app, &report, "Calibri");
    assert!(app.pending_hosted().is_empty());
    assert!(!app.pending().iter().any(|file| file.starts_with("Carlito")));
    assert!(
        report
            .rows()
            .iter()
            .any(|r| r.requested == "Calibri" && r.step == FontStep::Installed)
    );
    drop(source);
}

/// Without a hosted index the same family is replaced by Carlito, which is asked for.
#[test]
fn without_an_index_the_substitute_is_asked_for_as_before() {
    let (_source, app) = arriving();
    let app = Arc::new(app);
    width(&app, &Arc::new(FontReport::new()), "Calibri");
    assert!(
        app.pending().iter().any(|file| file.starts_with("Carlito")),
        "{:?}",
        app.pending()
    );
    assert!(app.pending_hosted().is_empty());
}

/// A family the index lacks is not held: its substitute is asked for.
#[test]
fn a_family_the_index_lacks_is_replaced_as_before() {
    let (_source, app) = arriving();
    let hosted = Arc::new(HostedFonts::new(entries(CALIBRI)));
    let app = Arc::new(app.with_hosted(hosted));
    width(&app, &Arc::new(FontReport::new()), "Cambria");
    assert!(
        app.pending().iter().any(|file| file.starts_with("Caladea")),
        "{:?}",
        app.pending()
    );
}

/// The chain's first link is the deck's own faces, then the hosted ones: a deck that carries the
/// family answers before the index does.
#[test]
fn the_decks_own_face_answers_before_the_hosted_one() {
    let hosted = Arc::new(HostedFonts::new(entries(CALIBRI)));
    hosted.supply(CALIBRI, Arc::new(common::font(CALIBRI)));
    let app = Arc::new(
        AppFonts::checked(DirectorySource::new(common::app_font_dir()))
            .expect("the set reads")
            .with_hosted(hosted),
    );
    let own = slideglance_font::BufferFontResolver::from_entries([(
        "Calibri",
        slideglance_font::FontFace::from_bytes(common::font("SlideglanceTest-Regular.ttf"), 0)
            .expect("parses"),
    )]);
    let chain = DocumentFontResolver::new(own, app);
    let face = chain.resolve("Calibri").expect("answered");
    assert_eq!(face.family_name().as_deref(), Some("Slideglance Test"));
}

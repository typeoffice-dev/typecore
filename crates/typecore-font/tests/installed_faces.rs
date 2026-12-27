//! The faces installed on the machine answer the families a deck names, between the deck's
//! own faces and the app set, and are reported with the file they were read from; a name the
//! chain adds in place of an absent family is still taken from the app set.

use crate::common;

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use sha2::{Digest, Sha256};
use typecore_font::{
    AppFonts, ChosenFaces, CjkPlatform, DirectorySource, DrawingFonts, FontMapping, FontReport,
    FontResolver, FontStep, FontStyle, InstalledFonts, PairedTextMeasurer, ScriptFontContext,
    SetFont, TextMeasurer, deck_resolver, default_font_mapping,
};

const SIZE_PT: f64 = 18.0;
/// Characters every fixture face carries.
const TEXT: &str = "Abxyz zyx";

/// A folder standing in for the machine's font folder, emptied first and removed after.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "typeslides-installed-faces-{}-{name}",
            std::process::id()
        ));
        // A folder an earlier run left holds nothing this one reads.
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("the folder is made");
        Self(dir)
    }

    fn put(&self, file: &str) -> Vec<u8> {
        let bytes = common::font(file);
        fs::write(self.0.join(file), &bytes).expect("the face is copied");
        bytes
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn app() -> AppFonts {
    AppFonts::checked(DirectorySource::new(common::app_font_dir()))
        .expect("the app font set reads a face; run scripts/fetch-fonts.py")
}

fn with_installed(folder: &Folder) -> Arc<AppFonts> {
    Arc::new(
        app().with_installed(Arc::new(InstalledFonts::in_directories(vec![
            folder.0.clone(),
        ]))),
    )
}

/// The width `text` has in `family`, measured through the deck chain over `app` as the layout
/// measures it.
fn width(app: &Arc<AppFonts>, report: &Arc<FontReport>, family: &str, bold: bool) -> f64 {
    width_with(&[], app, report, family, bold)
}

/// [`width`] with `deck` as the deck's own faces.
fn width_with(
    deck: &[SetFont],
    app: &Arc<AppFonts>,
    report: &Arc<FontReport>,
    family: &str,
    bold: bool,
) -> f64 {
    let resolver: Box<dyn FontResolver> =
        Box::new(deck_resolver(deck, app, report).expect("the deck faces parse"));
    let scripts = ScriptFontContext::empty();
    let mapping: FontMapping = default_font_mapping();
    let measurer =
        PairedTextMeasurer::new(resolver.as_ref(), &scripts, &mapping, CjkPlatform::MacOs);
    let style = FontStyle {
        bold,
        italic: false,
    };
    measurer.measure_text_width(TEXT, SIZE_PT, style, Some(family), None)
}

#[test]
fn a_family_the_deck_names_is_measured_in_the_installed_face_and_reported_with_its_file() {
    let folder = Folder::new("named");
    let bytes = folder.put("TypecoreTest-Regular.ttf");
    let on = with_installed(&folder);
    let own = [SetFont {
        bytes: Arc::new(bytes.clone()),
        family: None,
    }];
    let measured_own = width_with(
        &own,
        &Arc::new(app()),
        &Arc::new(FontReport::new()),
        "Typecore Test",
        false,
    );
    let report = Arc::new(FontReport::new());
    assert_eq!(width(&on, &report, "Typecore Test", false), measured_own);
    let rows: Vec<_> = report
        .rows()
        .into_iter()
        .filter(|row| row.requested == "Typecore Test")
        .collect();
    let digest: [u8; 32] = Sha256::digest(&bytes).into();
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].step, FontStep::Installed);
    assert_eq!(rows[0].used.as_deref(), Some("Typecore Test"));
    assert_eq!(rows[0].file, Some(digest));
    assert!(!report.substituted(), "{:?}", report.rows());
    let record = report.take_installed();
    assert_eq!(record.used, rows);
    assert!(record.asked.contains("typecoretest"), "{:?}", record.asked);

    // Asked by name alone, the family is one installed row too, not a supplied one beside it.
    let report = Arc::new(FontReport::new());
    let chain = deck_resolver(&[], &on, &report).expect("no deck faces to parse");
    assert!(chain.resolve("Typecore Test").is_some());
    let steps: Vec<FontStep> = report
        .rows()
        .into_iter()
        .filter(|row| row.requested == "Typecore Test")
        .map(|row| row.step)
        .collect();
    assert_eq!(steps, vec![FontStep::Installed]);

    // The same set without the installed faces draws the family in the last resort.
    let off = Arc::new(app());
    let report = Arc::new(FontReport::new());
    assert_ne!(width(&off, &report, "Typecore Test", false), measured_own);
    assert!(report.rows().iter().all(|r| r.step != FontStep::Installed));
    assert!(report.take_installed().is_empty());
}

/// An installed family is found as it would be were its files in the deck's `fonts/` folder:
/// its regular file for a plain run, its bold file for a bold one.
#[test]
fn an_installed_family_is_found_as_the_decks_own_folder_finds_it() {
    let folder = Folder::new("bold");
    let regular = folder.put("TypecoreTest-PairRegular.otf");
    let bold = folder.put("TypecoreTest-PairBold.otf");
    let installed = with_installed(&folder);
    let own = [
        SetFont {
            bytes: Arc::new(regular),
            family: None,
        },
        SetFont {
            bytes: Arc::new(bold),
            family: None,
        },
    ];
    let plain = Arc::new(app());
    for styled in [false, true] {
        let report = Arc::new(FontReport::new());
        assert_eq!(
            width(&installed, &report, "Typecore Test Pair", styled),
            width_with(&own, &plain, &report, "Typecore Test Pair", styled),
            "bold: {styled}"
        );
    }
    // The two files advance alike; the bold run is drawn from the bold file.
    let chain = deck_resolver(&[], &installed, &Arc::new(FontReport::new())).expect("no faces");
    let bold = FontStyle {
        bold: true,
        italic: false,
    };
    let styled = chain
        .resolve_variant_face("Typecore Test Pair", bold)
        .expect("the family has a bold file");
    assert!(styled.weight() >= 600, "{}", styled.weight());
    let plain = chain
        .resolve("Typecore Test Pair")
        .expect("the family has a regular file");
    assert!(plain.weight() < 600, "{}", plain.weight());
}

/// `Calibri` is replaced by `Carlito` from the app set even where the machine has a
/// `Carlito` installed: a substitute is the same on every machine. A deck that names
/// `Carlito` itself is measured in the installed one.
#[test]
fn a_substitute_is_taken_from_the_app_set_and_not_from_the_machine() {
    let folder = Folder::new("substitute");
    folder.put("Carlito-Regular.ttf");
    let app = with_installed(&folder);

    let report = Arc::new(FontReport::new());
    width(&app, &report, "Calibri", false);
    let calibri: Vec<_> = report
        .rows()
        .into_iter()
        .filter(|row| row.requested == "Calibri")
        .map(|row| (row.step, row.used))
        .collect();
    assert_eq!(
        calibri,
        vec![(FontStep::Mapped, Some("Carlito".to_string()))]
    );
    assert!(report.rows().iter().all(|r| r.step != FontStep::Installed));
    let record = report.take_installed();
    assert!(record.used.is_empty(), "{:?}", record.used);
    assert!(
        !record.asked.contains("carlito"),
        "a substitute is never asked of the machine: {:?}",
        record.asked
    );

    let report = Arc::new(FontReport::new());
    width(&app, &report, "Carlito", false);
    let carlito: Vec<_> = report
        .rows()
        .into_iter()
        .filter(|row| row.requested == "Carlito")
        .map(|row| row.step)
        .collect();
    assert_eq!(carlito, vec![FontStep::Installed]);
}

/// A family the renderer chose is asked as a substitute, though the machine has it, and so
/// is its style-suffixed spelling; the same name asked plainly is answered by the machine.
#[test]
fn a_chosen_family_is_not_asked_of_the_machine() {
    let folder = Folder::new("chosen");
    folder.put("Carlito-Regular.ttf");
    let app = with_installed(&folder);
    let report = Arc::new(FontReport::new());
    let chain = deck_resolver(&[], &app, &report).expect("no deck faces to parse");
    let chosen = ChosenFaces::of(&chain, ["Carlito"]);
    assert!(chosen.resolve("Carlito").is_some());
    // The suffixed spelling a styled lookup asks first is not asked of the machine either.
    let _ = chosen.resolve("Carlito Bold");
    let record = report.take_installed();
    assert!(record.is_empty(), "{record:?}");
    assert!(ChosenFaces::all(&chain).resolve("Carlito").is_some());
    assert!(report.take_installed().is_empty());
    assert!(chain.resolve("Carlito").is_some());
    assert_eq!(report.take_installed().used.len(), 1);
}

#[test]
fn without_an_app_set_the_installed_last_resort_ends_the_chain() {
    let folder = Folder::new("no-app-set");
    folder.put("TypecoreTest-Regular.ttf");
    let missing = folder.0.join("no-such-app-set");
    let installed =
        InstalledFonts::in_directories(vec![folder.0.clone()]).with_last_resort(&["Typecore Test"]);
    let set = Arc::new(
        AppFonts::new(DirectorySource::new(missing.clone()))
            .expect("the lock reads")
            .with_installed(Arc::new(installed)),
    );
    assert!(!set.reads_an_own_face());
    assert!(set.reads_a_face(), "{:?}", set.failures());
    set.require_a_face()
        .expect("the installed faces end the chain");
    let faces = set.last_resort_faces();
    assert_eq!(faces.len(), 1);
    assert_eq!(faces[0].family_name().as_deref(), Some("Typecore Test"));

    // A family neither the deck, the machine nor the absent set carries is measured in the
    // installed last resort, as the same face measures it when named.
    let report = Arc::new(FontReport::new());
    let unknown = width(&set, &report, "No Such Family", false);
    assert!(unknown > 0.0);
    assert_eq!(
        unknown,
        width(&set, &Arc::new(FontReport::new()), "Typecore Test", false)
    );

    // The same absent set without the installed faces ends in nothing.
    let bare = AppFonts::new(DirectorySource::new(missing)).expect("the lock reads");
    assert!(!bare.reads_a_face());
    assert!(bare.last_resort_faces().is_empty());
}

#[test]
fn an_app_set_that_reads_keeps_its_own_last_resort_with_the_installed_faces_on() {
    let folder = Folder::new("own-last-resort");
    folder.put("TypecoreTest-Regular.ttf");
    let installed =
        InstalledFonts::in_directories(vec![folder.0.clone()]).with_last_resort(&["Typecore Test"]);
    let on = app().with_installed(Arc::new(installed));
    let own: Vec<Option<String>> = app()
        .last_resort_faces()
        .iter()
        .map(|f| f.family_name())
        .collect();
    let with: Vec<Option<String>> = on
        .last_resort_faces()
        .iter()
        .map(|f| f.family_name())
        .collect();
    assert_eq!(own, with);
    assert!(on.reads_an_own_face());
}

/// A drawing keeps the run's own family when a face of it answered, the deck's or the app
/// set's, a styled face too, and leaves out the family a replacement or an installed face drew.
#[test]
fn a_drawing_keeps_the_families_drawn_in_their_own_face() {
    let folder = Folder::new("own-families");
    folder.put("TypecoreTest-Regular.ttf");
    let on = with_installed(&folder);
    let report = Arc::new(FontReport::new());
    let (_, fonts) = DrawingFonts::recording(|| {
        for family in ["Carlito", "Calibri", "Typecore Test"] {
            width(&on, &report, family, false);
        }
        width(&on, &report, "Liberation Sans", true);
    });
    assert_eq!(fonts.own, ["Carlito", "Liberation Sans"], "{fonts:?}");
    assert_eq!(fonts.installed.used.len(), 1, "{fonts:?}");
    assert_eq!(fonts.substituted.len(), 1, "{fonts:?}");
}

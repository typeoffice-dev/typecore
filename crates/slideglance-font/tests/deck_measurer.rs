//! A deck is measured in its own faces, then in the app set through the substitution table,
//! then in the app set's last-resort faces, and in nothing the machine holds.

mod common;

use std::sync::Arc;

use slideglance_font::{
    AppFonts, CjkPlatform, DirectorySource, FontFace, FontMapping, FontReport, FontResolver,
    FontStep, FontStyle, GlyphLinkStyle, PairedTextMeasurer, Script, ScriptFontContext, SetFont,
    TextMeasurer, deck_resolver, default_font_mapping,
};

const SIZE_PT: f64 = 18.0;

fn app() -> Arc<AppFonts> {
    Arc::new(
        AppFonts::checked(DirectorySource::new(common::app_font_dir()))
            .expect("the app font set reads a face; run scripts/fetch-fonts.py"),
    )
}

/// What the layout measures with: the renderer's chain walked by the renderer's rule.
struct Paired {
    resolver: Box<dyn FontResolver>,
    script_fonts: ScriptFontContext,
    mapping: FontMapping,
}

impl Paired {
    fn new(deck: &[SetFont], app: &Arc<AppFonts>, report: &Arc<FontReport>) -> Self {
        Self {
            resolver: Box::new(deck_resolver(deck, app, report).expect("the deck faces parse")),
            script_fonts: ScriptFontContext::empty(),
            mapping: default_font_mapping(),
        }
    }

    fn measurer(&self) -> PairedTextMeasurer<'_> {
        PairedTextMeasurer::new(
            self.resolver.as_ref(),
            &self.script_fonts,
            &self.mapping,
            CjkPlatform::MacOs,
        )
    }
}

fn width(measurer: &impl TextMeasurer, text: &str, family: &str, bold: bool) -> f64 {
    let style = FontStyle {
        bold,
        italic: false,
    };
    measurer.measure_text_width(text, SIZE_PT, style, Some(family), None)
}

/// The width `text` has in the face of `file` alone, measured the same way.
fn width_in_file(file: &str, text: &str) -> f64 {
    let set = [SetFont {
        bytes: Arc::new(common::font(file)),
        family: Some("Only Face".to_string()),
    }];
    let measurer = slideglance_font::font_set_measurer(&set).expect("the file parses");
    width(&measurer, text, "Only Face", false)
}

fn row_for(report: &FontReport, requested: &str) -> Option<(FontStep, Option<String>)> {
    report
        .rows()
        .into_iter()
        .find(|row| row.requested == requested)
        .map(|row| (row.step, row.used))
}

#[test]
fn an_office_family_is_measured_in_its_metric_clone() {
    let app = app();
    let report = Arc::new(FontReport::new());
    let paired = Paired::new(&[], &app, &report);
    let measurer = paired.measurer();
    let text = "Quarterly results";
    for (family, file) in [
        ("Calibri", "Carlito-Regular.ttf"),
        ("Arial", "LiberationSans-Regular.ttf"),
        ("Times New Roman", "LiberationSerif-Regular.ttf"),
        ("Courier New", "LiberationMono-Regular.ttf"),
        ("Cambria", "Caladea-Regular.ttf"),
        ("Segoe UI", "Selawik-Regular.ttf"),
    ] {
        assert_eq!(
            width(&measurer, text, family, false),
            width_in_file(file, text),
            "{family} was not measured in {file}"
        );
        assert_eq!(
            row_for(&report, family).map(|(step, _)| step),
            Some(FontStep::Mapped),
            "{family}: {:?}",
            report.rows()
        );
    }
    assert!(app.failures().is_empty(), "{:?}", app.failures());
}

/// A bold run of a mapped family is measured in the set's bold file, not in the regular one.
#[test]
fn a_bold_run_takes_the_bold_file() {
    let app = app();
    let paired = Paired::new(&[], &app, &Arc::new(FontReport::new()));
    let measurer = paired.measurer();
    let text = "Quarterly results";
    let regular = width(&measurer, text, "Arial", false);
    let bold = width(&measurer, text, "Arial", true);
    assert!(bold > regular, "bold {bold} against regular {regular}");
    assert_eq!(bold, {
        let set = [SetFont {
            bytes: Arc::new(common::font("LiberationSans-Bold.ttf")),
            family: Some("Only Face".to_string()),
        }];
        let only = slideglance_font::font_set_measurer(&set).expect("the file parses");
        width(&only, text, "Only Face", true)
    });
}

/// Every CJK script reaches the set's face for its region through one rule: the table names
/// the standalone Noto family and the pan-CJK file answers to it.
#[test]
fn each_cjk_script_reaches_its_regional_face() {
    let app = app();
    let report = Arc::new(FontReport::new());
    let paired = Paired::new(&[], &app, &report);
    let measurer = paired.measurer();
    for (family, text, file) in [
        ("맑은 고딕", "가나다라마", "NotoSansCJKkr-Regular.otf"),
        ("Yu Gothic", "ひらがな漢字", "NotoSansCJKjp-Regular.otf"),
        ("Microsoft YaHei", "简体中文", "NotoSansCJKsc-Regular.otf"),
        (
            "Microsoft JhengHei",
            "繁體中文",
            "NotoSansCJKtc-Regular.otf",
        ),
        ("바탕", "가나다라마", "NotoSerifCJKkr-Regular.otf"),
        ("MS Mincho", "ひらがな漢字", "NotoSerifCJKjp-Regular.otf"),
        ("SimSun", "简体中文", "NotoSerifCJKsc-Regular.otf"),
        ("PMingLiU", "繁體中文", "NotoSerifCJKtc-Regular.otf"),
    ] {
        assert_eq!(
            width(&measurer, text, family, false),
            width_in_file(file, text),
            "{family} was not measured in {file}"
        );
        assert_eq!(
            row_for(&report, family).map(|(step, _)| step),
            Some(FontStep::Mapped),
            "{family} reached its face by another step: {:?}",
            report.rows()
        );
    }
}

/// A character the run's face lacks is looked for in PowerPoint for Mac's glyph-link list for
/// the run's letterform, which the chain answers with the set's faces: Batang and MS Mincho
/// for a serif run, Malgun Gothic, MS Gothic and Microsoft JhengHei for a sans one, each the
/// regional Noto face the table maps it to. Every CJK script asks the same list.
#[test]
fn the_glyph_link_lists_are_answered_by_the_sets_faces() {
    let app = app();
    let resolver = deck_resolver(&[], &app, &Arc::new(FontReport::new())).expect("no deck faces");
    let families = |style, script| -> Vec<String> {
        resolver
            .linked_names(style, script)
            .iter()
            .filter_map(|name| resolver.resolve_linked(name))
            .filter_map(|face| face.family_name())
            .collect()
    };
    for script in [
        Script::Korean,
        Script::Japanese,
        Script::SimplifiedChinese,
        Script::TraditionalChinese,
    ] {
        assert_eq!(
            families(GlyphLinkStyle::Serif, script),
            ["Noto Serif CJK KR", "Noto Serif CJK JP"],
            "{script:?}"
        );
        assert_eq!(
            families(GlyphLinkStyle::Sans, script),
            ["Noto Sans CJK KR", "Noto Sans CJK JP", "Noto Sans CJK TC"],
            "{script:?}"
        );
    }
}

/// A face the deck carries answers before the app set's face of the same family.
#[test]
fn the_decks_own_face_wins_over_the_app_set() {
    let app = app();
    let deck = [SetFont {
        bytes: Arc::new(common::font("DejaVuSans.ttf")),
        family: Some("Liberation Sans".to_string()),
    }];
    let paired = Paired::new(&deck, &app, &Arc::new(FontReport::new()));
    let measurer = paired.measurer();
    let text = "Quarterly results";
    assert_eq!(
        width(&measurer, text, "Liberation Sans", false),
        width_in_file("DejaVuSans.ttf", text)
    );
    assert_ne!(
        width_in_file("DejaVuSans.ttf", text),
        width_in_file("LiberationSans-Regular.ttf", text),
        "the two faces measure alike, so this proves nothing"
    );
}

/// A Latin family nothing supplies is measured in PowerPoint for Mac's substitute for an
/// absent face, Calibri, which the set holds as Carlito; the report names the family.
#[test]
fn an_absent_family_takes_powerpoints_substitute_and_is_reported() {
    let app = app();
    let report = Arc::new(FontReport::new());
    let paired = Paired::new(&[], &app, &report);
    let measurer = paired.measurer();
    let text = "Quarterly results";
    let absent = "A Family Nothing Supplies";
    assert_eq!(
        width(&measurer, text, absent, false),
        width_in_file("Carlito-Regular.ttf", text)
    );
    assert_ne!(
        width_in_file("Carlito-Regular.ttf", text),
        width_in_file("LiberationSans-Regular.ttf", text),
        "the substitute and the last resort measure alike, so this proves nothing"
    );
    let row = row_for(&report, absent);
    assert!(
        row.as_ref()
            .is_some_and(|(step, _)| *step != FontStep::Unresolved),
        "{row:?} in {:?}",
        report.rows()
    );
}

/// The memory bound: measuring again holds no more than the first time did.
#[test]
fn measuring_again_holds_no_more_faces() {
    let app = app();
    let measure = || {
        let paired = Paired::new(&[], &app, &Arc::new(FontReport::new()));
        let measurer = paired.measurer();
        for family in ["Calibri", "맑은 고딕", "Arial"] {
            let _ = width(&measurer, "Quarterly 결과", family, false);
            let _ = width(&measurer, "Quarterly 결과", family, true);
        }
    };
    measure();
    let held = app.held_bytes();
    assert!(held > 0);
    for _ in 0..8 {
        measure();
        assert_eq!(app.held_bytes(), held, "a repeat read a face again");
    }
    let whole_set: usize = slideglance_font::app_font_files()
        .expect("the lock reads")
        .iter()
        .map(|file| common::font(&file.file).len())
        .sum();
    assert!(held < whole_set / 4, "held {held} of {whole_set}");
}

/// The face the app set answers with is the file the lock pins, not merely one of that name.
#[test]
fn the_set_answers_with_the_pinned_file() {
    let app = app();
    let face = app
        .face("Noto Sans KR", FontStyle::default())
        .expect("the standalone name reaches the pan-CJK file");
    let expected = FontFace::from_bytes(common::font("NotoSansCJKkr-Regular.otf"), 0)
        .expect("the file parses");
    assert_eq!(face.data(), expected.data());
}

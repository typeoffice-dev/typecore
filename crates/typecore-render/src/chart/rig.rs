//! A chart drawn for the chart modules' tests: a document of the Office theme
//! ([`Document`]), the heuristic measurer SlideGlance 1's layout measured with, and no
//! fonts, so a chart's text is laid out and not drawn.

use std::cell::{OnceCell, RefCell};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, LazyLock};

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{DisplayList, Item};
use typecore_font::{
    BufferFontResolver, CjkPlatform, FontFace, FontMapping, HeuristicTextMeasurer,
    ScriptFontContext, TextMeasurer, env,
};
use typecore_math::typeset::MathFontSource;
use typecore_model::chart::{
    self, CategoryNumbers, ChartData, ChartSeries, ChartType, PointName, RadarStyle, ShapeLook,
};
use typecore_model::relationship::{RelKind, RelTarget, Relationship};
use typecore_model::resolve::{DrawingDefaults, Fill, LineJoin, Theme, stated_language};
use typecore_model::schema::{a, c};
use typecore_text::EquationFace;

pub(crate) use self::letters::Letters;
use self::letters::Shown;
use super::common::blanks::settle;
use super::common::colors::automatic_color;
use super::common::numbers::Numbers;
use super::context::{Chart, Env, Sink};
use super::frame::chart_items;
use super::picture::MAX_CHART_COPIES;
use super::style::StyleLook;
use super::text::{TEXT_GRID, chart_theme};
use super::{PAGE_POINTS, chart_measurer};
use crate::page_pictures::PagePictures;
use crate::page_work::PageWork;
use crate::spec::Paints;
pub(crate) use crate::test_support::drawn::{
    Drawn, Leaf, Run, colour, filled, fills, groups, hex, last_width, leaves, near, numbers, paths,
    runs, runs_of, segments, stroked,
};
use crate::test_support::{CLR_SCHEME, Files, part, xml};
use crate::text::{Faces, PAGE_CHARACTERS, TextFonts};
use crate::three_d::PAGE_PLANES;
use crate::ui_language::UiLanguage;

pub(crate) mod against;
mod letters;
pub(crate) mod painted;
pub(crate) mod parts;
pub(crate) mod words;

/// The Office theme: its colours ([`CLR_SCHEME`]), Calibri Light over Calibri, and the format scheme
/// `formats`, an `a:fmtScheme` or nothing.
fn office_theme(formats: &str) -> String {
    format!(
        r#"<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="t"><a:themeElements><a:clrScheme name="c">{CLR_SCHEME}</a:clrScheme><a:fontScheme name="f"><a:majorFont><a:latin typeface="Calibri Light"/><a:ea typeface=""/><a:cs typeface=""/></a:majorFont><a:minorFont><a:latin typeface="Calibri"/><a:ea typeface=""/><a:cs typeface=""/></a:minorFont></a:fontScheme>{formats}</a:themeElements></a:theme>"#
    )
}

/// A format scheme that fills and rules in the plain colour it is given, its lines `emu` wide.
fn plain_formats(emu: u32) -> String {
    let fill = r#"<a:solidFill><a:schemeClr val="phClr"/></a:solidFill>"#;
    let line = format!(r#"<a:ln w="{emu}" cap="flat">{fill}</a:ln>"#);
    let effects = "<a:effectStyle><a:effectLst/></a:effectStyle>";
    let [fills, lines, effects] = [fill, line.as_str(), effects].map(|one| one.repeat(3));
    format!(
        r#"<a:fmtScheme name="f"><a:fillStyleLst>{fills}</a:fillStyleLst><a:lnStyleLst>{lines}</a:lnStyleLst><a:effectStyleLst>{effects}</a:effectStyleLst><a:bgFillStyleLst>{fills}</a:bgFillStyleLst></a:fmtScheme>"#
    )
}

/// The colour map that maps every theme colour to itself.
const COLOR_MAP: &str = r#"<a:clrMap xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/>"#;

/// The values the rig's document takes where no stage states one: lines joined round.
pub(crate) const DRAWING_DEFAULTS: DrawingDefaults = DrawingDefaults {
    line_join: LineJoin::Round,
};

/// Settles `data` ([`settle`]) as a chart of a document whose text is in no language.
pub(crate) fn settled(data: &mut ChartData<'_>) {
    let numbers = Numbers::of(data, None);
    settle(data, &numbers);
}

/// The document charts are drawn against: a theme with its colours mapped to themselves, the
/// files its parts relate and its default text style.
pub(crate) struct Document {
    pub theme: a::OfficeStyleSheet,
    pub color_map: a::ColorMapping,
    pub files: Files,
    pub default_text_style: Option<Box<a::TextListStyle>>,
}

impl Default for Document {
    fn default() -> Self {
        Self {
            theme: part(&office_theme("")),
            color_map: part(COLOR_MAP),
            files: Files::default(),
            default_text_style: None,
        }
    }
}

impl Document {
    /// The theme's colour, font and format schemes under the colour map.
    pub(crate) fn theme(&self) -> Theme<'_> {
        Theme {
            color_map: Some(&self.color_map),
            ..Theme::of(self.theme.theme_elements.as_deref(), &[])
        }
    }

    /// The language the default text style states.
    pub(crate) fn default_language(&self) -> Option<&str> {
        stated_language(self.default_text_style.as_deref()?)
    }
}

/// A series of `values` stating the colour `hex`, its line not smoothed.
pub(crate) fn series<'a>(values: &[f64], hex: &str) -> ChartSeries<'a> {
    ChartSeries {
        name: Some("S".to_owned()),
        values: values.to_vec(),
        color: colour(hex),
        color_stated: true,
        smooth: Some(false),
        ..ChartSeries::default()
    }
}

/// Categories whose cells hold `numbers` in the format `code`.
pub(crate) fn numbered(code: &str, numbers: &[f64]) -> CategoryNumbers {
    let names = numbers.iter().map(|value| PointName::Number {
        value: *value,
        format: Some(code.to_owned()),
    });
    CategoryNumbers {
        format: Some(code.to_owned()),
        names: names.collect(),
    }
}

/// The `c:cat` whose cache holds `names`.
pub(crate) fn category_source(names: &[&str]) -> c::AxDataSource {
    let point = |(i, name): (usize, &&str)| format!(r#"<c:pt idx="{i}"><c:v>{name}</c:v></c:pt>"#);
    let points: String = names.iter().enumerate().map(point).collect();
    let count = names.len();
    xml(&format!(
        r#"<c:cat><c:strRef><c:f>A</c:f><c:strCache><c:ptCount val="{count}"/>{points}</c:strCache></c:strRef></c:cat>"#
    ))
}

/// What the series of [`chart_data`] name their categories by.
static CATEGORIES: LazyLock<c::AxDataSource> = LazyLock::new(|| category_source(&["A", "B", "C"]));

/// The look a `c:spPr` states that fills in `color` alone.
pub(crate) fn filled_in(color: ResolvedColor) -> ShapeLook<'static> {
    let fill = xml(&solid_fill(color));
    ShapeLook {
        fill: Some(Fill::Solid(Box::leak(Box::new(fill)))),
        ..ShapeLook::default()
    }
}

/// The look a `c:spPr` states that draws its line in `color` alone.
pub(crate) fn ruled_in(color: ResolvedColor) -> ShapeLook<'static> {
    let line = xml(&format!("<a:ln>{}</a:ln>", solid_fill(color)));
    ShapeLook {
        line: Some(Box::leak(Box::new(line))),
        ..ShapeLook::default()
    }
}

/// The `a:solidFill` of `color`, opaque.
fn solid_fill(color: ResolvedColor) -> String {
    let Rgb { r, g, b } = color.rgb;
    format!(r#"<a:solidFill><a:srgbClr val="{r:02X}{g:02X}{b:02X}"/></a:solidFill>"#)
}

/// `one`, which states its colour where a series of `chart_type` draws in it: in its line where it draws one
/// ([`ChartType::draws_lines`]), else in its fill. One that states a look of its own keeps that.
pub(crate) fn stated_in(mut one: ChartSeries<'_>, chart_type: ChartType) -> ChartSeries<'_> {
    if one.color_stated && one.look == ShapeLook::default() {
        one.look = if chart_type.draws_lines(false, None) {
            ruled_in(one.color)
        } else {
            filled_in(one.color)
        };
    }
    one
}

/// Takes the look of `one` from it, whose colour then is its automatic one.
pub(crate) fn unstate(one: &mut ChartSeries<'_>) {
    one.color_stated = false;
    one.automatic = one.color;
    one.look = ShapeLook::default();
}

/// A chart of `chart_type` over the categories A, B and C, whose series state their colours
/// ([`stated_in`]).
pub(crate) fn chart_data<'a>(chart_type: ChartType, series: Vec<ChartSeries<'a>>) -> ChartData<'a> {
    let series = series.into_iter().map(|one| {
        let kind = one.sub_chart_type.unwrap_or(chart_type);
        ChartSeries {
            across: Some(&*CATEGORIES),
            ..stated_in(one, kind)
        }
    });
    let series = series.collect();
    dealt(ChartData {
        chart_type,
        series,
        categories: vec!["A".to_owned(), "B".to_owned(), "C".to_owned()],
        ..ChartData::default()
    })
}

/// A filled radar chart of `series`, whose colours are those of their areas.
pub(crate) fn filled_radar<'a>(series: Vec<ChartSeries<'a>>) -> ChartData<'a> {
    let filled = series
        .into_iter()
        .map(|one| stated_in(one, ChartType::Area));
    ChartData {
        radar_style: Some(RadarStyle::Filled),
        ..chart_data(ChartType::Radar, filled.collect())
    }
}

/// `chart` with the automatic colour of its place under its theme and its style given to every series.
pub(crate) fn dealt(mut chart: ChartData<'_>) -> ChartData<'_> {
    let places = chart.series.len();
    for at in 0..places {
        let place = chart.series[at].index.map_or(at, |index| index as usize);
        chart.series[at].automatic = automatic_color(&chart, place, places);
    }
    chart
}

/// The document charts are drawn against, and how a chart reads its pictures and its own
/// words.
#[derive(Default)]
pub(crate) struct Rig {
    pub document: Document,
    /// The chart part's relationships, which its pictures are found through.
    pub rels: Vec<Relationship>,
    /// The language of the text the chart provides itself.
    pub ui_language: UiLanguage,
    /// Whether the page is drawn in black and white alone.
    pub monochrome: bool,
    /// Whether the points of a chart are drawn apart, as a build shows them one by one.
    pub apart: bool,
    /// The characters the page has for the chart's text, where not all of a page's.
    pub words: Option<u64>,
    /// The points the page has for its charts, where not all of a page's.
    pub points: Option<u64>,
}

impl Rig {
    /// The same rig drawing in `ui_language`.
    pub(crate) fn in_language(mut self, ui_language: UiLanguage) -> Self {
        self.ui_language = ui_language;
        self
    }

    /// A rig whose chart part relates `rId1` to the picture file `bytes`.
    pub(crate) fn with_picture(bytes: Vec<u8>) -> Self {
        let path = "ppt/media/image1.png".to_owned();
        let mut document = Document::default();
        document.files.0.insert(path.clone(), Arc::from(bytes));
        Self {
            document,
            rels: vec![Relationship {
                id: "rId1".to_owned(),
                kind: RelKind::Image,
                target: RelTarget::Asset(path),
            }],
            ..Self::default()
        }
    }

    /// A rig whose document's theme is the Office theme with plain formats, their lines `emu` wide.
    pub(crate) fn with_lines(emu: u32) -> Self {
        Self::with_dark("000000", emu)
    }

    /// [`Self::with_lines`] under a theme whose `dk1` is `dark`.
    pub(crate) fn with_dark(dark: &str, emu: u32) -> Self {
        let of = |dark: &str| format!(r#"<a:dk1><a:srgbClr val="{dark}"/></a:dk1>"#);
        let theme = office_theme(&plain_formats(emu)).replace(&of("000000"), &of(dark));
        Self::with_theme(&theme)
    }

    /// A rig whose document's theme is `theme`, a whole `a:theme` part.
    pub(crate) fn with_theme(theme: &str) -> Self {
        Self {
            document: Document {
                theme: part(theme),
                ..Document::default()
            },
            ..Self::default()
        }
    }

    /// The chart `xml` (a `c:chartSpace` part) states, read under the rig's theme.
    pub(crate) fn chart_space(xml: &str) -> c::ChartSpace {
        part(xml)
    }

    /// The values `space` draws, read under the rig's theme.
    pub(crate) fn read<'s>(&'s self, space: &'s c::ChartSpace) -> ChartData<'s> {
        chart::read(&self.document.theme(), space)
            .expect("a chart reads")
            .expect("a chart")
    }

    /// `f` applied to `data` with what it is drawn against.
    pub(crate) fn with<R>(&self, data: &ChartData<'_>, f: impl FnOnce(&Chart<'_, '_>) -> R) -> R {
        self.with_text(data, &HeuristicTextMeasurer, None, f)
    }

    /// `f` applied to `data` laid out with `measurer`, its text drawn where `equations`
    /// stands for fonts given.
    pub(crate) fn with_text<R>(
        &self,
        data: &ChartData<'_>,
        measurer: &dyn TextMeasurer,
        equations: Option<&EquationFace<'_>>,
        f: impl FnOnce(&Chart<'_, '_>) -> R,
    ) -> R {
        let schemes = self.document.theme();
        let palette = schemes.palette().expect("a palette");
        let mut list = DisplayList::new(960.0, 540.0).expect("a list");
        let mut faces = Faces::default();
        let mut solids = PageWork::new(PAGE_PLANES);
        let mut points = PageWork::new(self.points.unwrap_or(PAGE_POINTS));
        let mut words = PageWork::new(self.words.unwrap_or(PAGE_CHARACTERS));
        let pictures = Rc::<PagePictures>::default();
        let paints = Paints {
            palette: &palette,
            rels: &self.rels,
            resources: &self.document.files,
            linked: None,
            pictures: &pictures,
        };
        let style = StyleLook::read(data, &paints, &schemes).expect("a style");
        let theme = chart_theme(data, &style, &palette).expect("a theme");
        let env = Env {
            palette,
            default_language: self.document.default_language(),
            drawing_defaults: DRAWING_DEFAULTS,
            resources: &self.document.files,
            linked: None,
            pictures: Rc::clone(&pictures),
            rels: &self.rels,
            schemes,
            style,
            monochrome: self.monochrome,
            theme,
            measurer,
            equations,
            ui_language: self.ui_language,
            marks: self.apart.then(|| "chart".to_owned()),
            places: RefCell::default(),
            numbers: Numbers::of(data, self.document.default_language()),
            names: OnceCell::new(),
            sink: RefCell::new(Sink {
                list: &mut list,
                faces: &mut faces,
                notes: Vec::new(),
                copies_left: MAX_CHART_COPIES,
                solids: &mut solids,
                words: &mut words,
                points: &mut points,
                parts: Vec::new(),
            }),
        };
        f(&Chart::of(data, &env))
    }

    /// Everything `data` draws in a frame `w` by `h` px.
    pub(crate) fn draw(&self, data: &ChartData<'_>, w: f64, h: f64) -> Vec<Item> {
        self.with(data, |chart| chart_items(chart, w, h).expect("a chart"))
    }

    /// What drawing `data` in a frame `w` by `h` px reports as left out or approximated.
    pub(crate) fn notes(&self, data: &ChartData<'_>, w: f64, h: f64) -> Vec<&'static str> {
        self.with(data, |chart| {
            chart_items(chart, w, h).expect("a chart");
            chart.env.sink.borrow().notes.clone()
        })
    }

    /// [`Rig::with`] with the chart's text measured and drawn in DejaVu Sans, which stands
    /// for Calibri and Arial.
    pub(crate) fn with_fonts<R>(
        &self,
        data: &ChartData<'_>,
        f: impl FnOnce(&Chart<'_, '_>) -> R,
    ) -> R {
        Self::with_faces(|faces| {
            let equations = EquationFace::new(MathFontSource::bundled);
            self.with_text(data, faces, Some(&equations), f)
        })
    }

    /// [`Rig::with`] with the chart's text as wide as `letters`, its runs drawn where they stand.
    pub(crate) fn with_letters<R>(
        &self,
        data: &ChartData<'_>,
        letters: &Letters,
        f: impl FnOnce(&Chart<'_, '_>) -> R,
    ) -> R {
        Self::with_faces(|faces| {
            let equations = EquationFace::new(MathFontSource::bundled);
            self.with_text(data, &Shown { letters, faces }, Some(&equations), f)
        })
    }

    /// [`Rig::with`] with the chart's text measured and drawn in Carlito of the app font set, whose letters
    /// and lines are as wide and as high as Calibri's, for which it stands.
    pub(crate) fn with_calibri<R>(
        &self,
        data: &ChartData<'_>,
        f: impl FnOnce(&Chart<'_, '_>) -> R,
    ) -> R {
        let carlito = app_font("Carlito-Regular.ttf");
        Self::with_face(&["Calibri"], &carlito, |faces| {
            let equations = EquationFace::new(MathFontSource::bundled);
            self.with_text(data, faces, Some(&equations), f)
        })
    }

    /// `f` applied to a measurer that holds DejaVu Sans for the faces the decks of the probes state.
    fn with_faces<R>(f: impl FnOnce(&dyn TextMeasurer) -> R) -> R {
        let bytes = include_bytes!("../../../../testing/fixtures/fonts/DejaVuSans.ttf");
        Self::with_face(&["Calibri", "Arial", "Malgun Gothic"], bytes, f)
    }

    /// `f` applied to the measurer of a page's charts where the page holds the face of `bytes` for each of
    /// `families` and no other.
    fn with_face<R>(families: &[&str], bytes: &[u8], f: impl FnOnce(&dyn TextMeasurer) -> R) -> R {
        let mut resolver = BufferFontResolver::new();
        for &family in families {
            resolver.insert(
                family,
                FontFace::from_bytes(bytes.to_vec(), 0).expect("a face"),
            );
        }
        let fonts = TextFonts {
            resolver: &resolver,
            mapping: &FontMapping::new(),
            platform: CjkPlatform::Other,
        };
        let scripts = ScriptFontContext::new(BTreeMap::new(), BTreeMap::new());
        f(chart_measurer(Some(fonts), &scripts, TEXT_GRID).as_ref())
    }

    /// [`Rig::draw`] with the chart's text measured and drawn in DejaVu Sans.
    pub(crate) fn draw_text(&self, data: &ChartData<'_>, w: f64, h: f64) -> Vec<Item> {
        self.with_fonts(data, |chart| chart_items(chart, w, h).expect("a chart"))
    }

    /// The plot the layout puts `data` in, its text measured in DejaVu Sans.
    pub(crate) fn plot_text(&self, data: &ChartData<'_>, w: f64, h: f64) -> super::scale::Rect {
        self.with_fonts(data, |chart| {
            super::layout::chart_layout(chart, w, h)
                .expect("a layout")
                .plot
        })
    }
}

/// The file `name` of the app font set (`$TYPECORE_FONTS`, or `target/fonts` at the repository root).
fn app_font(name: &str) -> Vec<u8> {
    let dir = env::FONTS.get().map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/fonts"),
        PathBuf::from,
    );
    fs::read(dir.join(name)).unwrap_or_else(|e| panic!("{name}: {e}; run scripts/fetch-fonts.py"))
}

/// An `a:ln` read from `xml` (its namespaces given), for a series or an axis to state.
pub(crate) fn line(fragment: &str) -> a::LineProperties {
    xml(fragment)
}

/// An `a:effectLst` read from `fragment`.
pub(crate) fn effects(fragment: &str) -> a::EffectList {
    xml(fragment)
}

/// A text body read from `fragment`, for an axis, a legend or labels to state.
pub(crate) fn body(fragment: &str) -> a::TextBody {
    xml(fragment)
}

/// The body of a title typed as `text` in one plain run, which states nothing of its look. It
/// is kept until the tests end, so that a chart of any lifetime borrows it.
pub(crate) fn typed(text: &str) -> Option<&'static a::TextBody> {
    let plain = body(&format!(
        "<a:txBody><a:bodyPr/><a:p><a:r><a:t>{text}</a:t></a:r></a:p></a:txBody>"
    ));
    Some(Box::leak(Box::new(plain)))
}

/// A text body whose paragraphs state `pt` as their size.
pub(crate) fn sized(pt: u32) -> a::TextBody {
    body(&format!(
        r#"<a:txBody><a:bodyPr/><a:p><a:pPr><a:defRPr sz="{}"/></a:pPr><a:endParaRPr/></a:p></a:txBody>"#,
        pt * 100
    ))
}

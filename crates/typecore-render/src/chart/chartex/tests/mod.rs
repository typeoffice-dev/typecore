//! Extended charts drawn for the module's tests: the Office theme of the chart rig's
//! [`Document`], and either the heuristic measurer with no fonts (the
//! chart is laid out and its text not drawn) or DejaVu Sans standing for Calibri.

mod drawing;
mod layout;
mod limits;
mod numbers;
mod readings;
mod readings_box_labels;
mod readings_box_labels_probe;
mod readings_boxes;
mod readings_g0;
mod readings_percentage;

use std::cell::{OnceCell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

use typecore_color::ResolvedColor;
use typecore_draw::{DisplayList, Item};
use typecore_font::{
    BufferFontResolver, CjkPlatform, FontFace, FontMapping, HeuristicTextMeasurer,
    PairedTextMeasurer, ScriptFontContext, TextMeasurer,
};
use typecore_math::typeset::MathFontSource;
use typecore_model::chartex::{ChartExData, read};
use typecore_model::schema::cx;
use typecore_text::EquationFace;
use typecore_text::chart::ChartTheme;

use super::chart_items;
use crate::chart::PAGE_POINTS;
use crate::chart::common::numbers::Numbers;
use crate::chart::context::{Env, Sink};
use crate::chart::picture::MAX_CHART_COPIES;
use crate::chart::rig::{DRAWING_DEFAULTS, Document};
use crate::chart::style::StyleLook;
use crate::page_work::PageWork;
pub(super) use crate::test_support::chartex::{data_of, plot, space};
use crate::text::{Faces, PAGE_CHARACTERS};
use crate::three_d::PAGE_PLANES;
use crate::ui_language::UiLanguage;

/// The document extended charts are drawn against.
#[derive(Default)]
pub(super) struct Rig {
    document: Document,
    pub ui_language: UiLanguage,
}

impl Rig {
    /// The same rig drawing in `ui_language`.
    pub fn in_language(mut self, ui_language: UiLanguage) -> Self {
        self.ui_language = ui_language;
        self
    }

    /// What `space` draws, read under the rig's theme.
    pub fn read<'s>(&'s self, space: &'s cx::ChartSpace) -> ChartExData<'s> {
        read(&self.document.theme(), space)
            .expect("a chart reads")
            .expect("a chart")
    }

    fn draw_with(
        &self,
        data: &ChartExData<'_>,
        (w, h): (f64, f64),
        measurer: &dyn TextMeasurer,
        equations: Option<&EquationFace<'_>>,
    ) -> Vec<Item> {
        let schemes = self.document.theme();
        let mut list = DisplayList::new(960.0, 540.0).expect("a list");
        let mut faces = Faces::default();
        let mut solids = PageWork::new(PAGE_PLANES);
        let mut words = PageWork::new(PAGE_CHARACTERS);
        let mut points = PageWork::new(PAGE_POINTS);
        let env = Env {
            palette: schemes.palette().expect("a palette"),
            default_language: self.document.default_language(),
            drawing_defaults: DRAWING_DEFAULTS,
            resources: &self.document.files,
            linked: None,
            pictures: Rc::default(),
            rels: &[],
            schemes,
            style: StyleLook::default(),
            monochrome: false,
            theme: ChartTheme {
                minor_face: data.theme.minor_font.clone(),
                minor_ea_face: data.theme.minor_font_ea.clone(),
                text_color: ResolvedColor::opaque(data.theme.text),
                lang: None,
                space_size_pt: None,
            },
            measurer,
            equations,
            ui_language: self.ui_language,
            marks: None,
            places: RefCell::default(),
            numbers: Numbers::extended(self.document.default_language()),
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
        let kind = data.kind().expect("a kind");
        chart_items(&env, data, kind, (w, h)).expect("a chart")
    }

    /// Everything `data` draws in a frame `w` by `h` px, laid out by the heuristic measurer
    /// and its text not drawn.
    pub fn draw(&self, data: &ChartExData<'_>, size: (f64, f64)) -> Vec<Item> {
        self.draw_with(data, size, &HeuristicTextMeasurer, None)
    }

    /// [`Rig::draw`] with the text measured and drawn in DejaVu Sans as Calibri.
    pub fn draw_text(&self, data: &ChartExData<'_>, size: (f64, f64)) -> Vec<Item> {
        let bytes = include_bytes!("../../../../../../testing/fixtures/fonts/DejaVuSans.ttf");
        let mut resolver = BufferFontResolver::new();
        resolver.insert(
            "Calibri",
            FontFace::from_bytes(bytes.to_vec(), 0).expect("a face"),
        );
        let mapping = FontMapping::new();
        let scripts = ScriptFontContext::new(BTreeMap::new(), BTreeMap::new());
        let measurer = PairedTextMeasurer::new(&resolver, &scripts, &mapping, CjkPlatform::Other);
        let equations = EquationFace::new(MathFontSource::bundled);
        self.draw_with(data, size, &measurer, Some(&equations))
    }
}

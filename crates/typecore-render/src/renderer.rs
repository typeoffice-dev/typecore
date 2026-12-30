//! The state of one part being drawn ([`Renderer`]) and what a drawing reports ([`Rendered`]):
//! what was left out, drawn approximately or drawn as nothing, and the geometry an editor asks.

use std::borrow::Cow;
use std::rc::Rc;
use std::sync::Arc;

use typecore_draw::{Affine, DisplayList, Group, ImageData, Item, Paint, Rect};
use typecore_font::{ChosenFaces, FontFace, FontResolver, FontStep, FontStyle, resolve_styled};
// `Walk` is also the edit geometry's walk over the shape tree.
use typecore_font::Walk as FontWalk;
use typecore_model::element::{ElementView, NonVisual};
use typecore_model::resolve::{DrawingDefaults, Palette, Source};

use crate::boxes::edit::{
    CellFrame, ElementGeometry, FilledPicture, Record, Walk, preserved, record,
};
use crate::boxes::shape_edit::{PictureCrop, WarpFrame};
use crate::boxes::text::{KeyedItemBreak, PlacedText};
use crate::chart::PAGE_POINTS;
use crate::copies::keyed_once;
use crate::effects::group::{Gathered, PAGE_COPIES};
use crate::element_style::{Composing, CropShown, ElementStyle};
use crate::error::RenderError;
use crate::frame_content::FrameContent;
use crate::geometry::{GEOMETRY_PAST_PAGE, Geometry, PAGE_PARTS};
use crate::inheritance::Inheritance;
use crate::model3d;
use crate::page_pictures::PagePictures;
use crate::page_work::PageWork;
use crate::resources::{DrawingResources, LinkTargets, carried_link};
use crate::spec::Paints;
use crate::svg_fonts::{chosen, requested_family, with_families};
use crate::text::Composed;
use crate::text::{BodyGeometry, Faces, PAGE_CHARACTERS, TextState};
use crate::three_d::PAGE_PLANES;
use crate::three_d::spec::SceneSpec;
use crate::tones::RaisedTones;
use crate::ui_language::UiLanguage;
use typecore_model::linked::LinkedSource;
use typecore_model::relationship::Relationship;
use typecore_model::schema::a;
use typecore_text::units::TextUnit;

/// What the renderer does with something it does not draw yet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Unported {
    /// Leave it out and say so in [`Rendered::not_drawn`].
    #[default]
    Report,
    /// Refuse the page with [`RenderError::NotImplemented`].
    Refuse,
}

/// The key of the group drawing part `part` (from 0; a word a line wraps inside goes on in a
/// further part on the next line) of word `word` (from 0) of paragraph `paragraph` of the text
/// of the shape keyed `shape`, when [`Renderer::text_units`] asks for one.
#[must_use]
pub fn word_key(shape: &str, paragraph: usize, word: usize, part: usize) -> String {
    if part == 0 {
        format!("{shape}#p{paragraph}w{word}")
    } else {
        format!("{shape}#p{paragraph}w{word}-{part}")
    }
}

/// The key of the group drawing letter `letter` (from 0) of paragraph `paragraph` of the text
/// of the shape keyed `shape`, when [`Renderer::text_units`] asks for one.
#[must_use]
pub fn letter_key(shape: &str, paragraph: usize, letter: usize) -> String {
    format!("{shape}#p{paragraph}l{letter}")
}

/// The key of the group drawing point `category` of series `series` (both from 0, the series
/// in plot order) of the chart in the frame keyed `frame`, when
/// [`Renderer::graphic_parts`] asks for one; `suffix` tells the point's further groups
/// apart (`h` its shadow, `g` the glow under its bar, `o` the line round it, `s` the line that ends at it, `e` its error
/// bars, `v` the high-low line of its category, `l` its label).
#[must_use]
pub fn chart_point_key(frame: &str, series: usize, category: usize, suffix: &str) -> String {
    format!("{frame}#s{series}c{category}{suffix}")
}

/// The key of the group drawing what the shape keyed `shape` draws under its words, its fill and
/// its line, when [`Renderer::graphic_parts`] asks for one.
#[must_use]
pub fn background_key(shape: &str) -> String {
    format!("{shape}#bg")
}

/// What a group drawn apart for a build shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChartPart {
    /// What stands under the parts: a run of a chart's background (its area, axes, gridlines,
    /// legend and titles), or a shape's fill and line without its words.
    Background,
    /// One point of one series (in plot order), with its label and shadow; a line chart's
    /// series also in one of its points' groups when `category` is `None`.
    Point {
        series: Option<usize>,
        category: Option<usize>,
    },
}

/// A group drawn apart for a build ([`Renderer::graphic_parts`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphicPartBox {
    /// The key of the graphic frame the chart is in, or of the shape.
    pub shape: String,
    pub part: ChartPart,
    /// The key of the group.
    pub key: String,
}

/// The key of the group drawing paragraph `paragraph` (from 0) of the text of the shape keyed
/// `shape`, when [`Renderer::text_ranges`] asks for one.
#[must_use]
pub fn paragraph_key(shape: &str, paragraph: usize) -> String {
    format!("{shape}#p{paragraph}")
}

/// The key of the `n`th copy (from 1) of the group keyed `key`, one of the keys above: the group drawn
/// again where the element is, as one with effects of its own inside a group with effects.
#[must_use]
pub fn copy_key(key: &str, n: usize) -> String {
    format!("{key}*{n}")
}

/// The key of the group the one keyed `key` is a copy of ([`copy_key`]); `key` itself for a group
/// that is none. A copy stands as the group it repeats stands.
#[must_use]
pub fn copied_key(key: &str) -> &str {
    match key.rsplit_once('*') {
        Some((group, n))
            if is_part_key(group) && !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) =>
        {
            group
        }
        _ => key,
    }
}

/// Whether `key` names a part of an element (one of the keys above), and not the element itself.
#[must_use]
pub fn is_part_key(key: &str) -> bool {
    key.contains('#')
}

/// Something of the page the renderer left out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotDrawn {
    /// The element's key, as its group in the display list carries it.
    pub key: String,
    /// What was left out.
    pub what: &'static str,
}

/// Something of the page the renderer drew other than as PowerPoint draws
/// it: an effect drawn approximately, or a part left out because the document
/// holds nothing to draw it from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Approximated {
    /// The element's key, as its group in the display list carries it.
    pub key: String,
    /// What was approximated.
    pub what: &'static str,
}

/// Something of the page PowerPoint draws as nothing and the renderer draws as nothing too:
/// information, not a gap, for a document written by a program that PowerPoint then shows with
/// the element missing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Undrawn {
    /// The element's key, as its group in the display list carries it.
    pub key: String,
    /// What PowerPoint draws as nothing.
    pub what: &'static str,
}

/// A page drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct Rendered {
    pub list: DisplayList,
    /// The faces the list's glyph runs are drawn in, index for index with
    /// its face table: what a backend outlines a glyph from.
    pub faces: Faces,
    /// What the renderer left out, in drawing order.
    pub not_drawn: Vec<NotDrawn>,
    /// What the renderer drew approximately, in drawing order. These never
    /// refuse a page under [`Unported::Refuse`].
    pub approximated: Vec<Approximated>,
    /// What PowerPoint draws as nothing and was drawn as nothing, in drawing order.
    pub undrawn: Vec<Undrawn>,
    /// Where each shape's and table cell's words stand, in drawing order;
    /// empty unless [`Renderer::records_text`] asked. One box a drawn
    /// character, held as long as the drawing ([`SlideText`] answers from
    /// them).
    ///
    /// [`SlideText`]: crate::boxes::text::SlideText
    pub text: Vec<PlacedText>,
    /// Every paragraph whose forced breaks are not what the middle-dot and
    /// parenthesis rule needs, in drawing order; empty unless
    /// [`Renderer::records_text`] asked.
    pub item_breaks: Vec<KeyedItemBreak>,
    /// What edit mode knows of each element of the page's parts' own shape trees, in drawing
    /// order; none of an element drawn while [`Renderer::records_elements`] did not ask. Held as
    /// long as the drawing
    /// ([`crate::boxes::edit`] answers from them).
    pub elements: Vec<ElementGeometry>,
    /// Where each paragraph drawn in a group of its own stands, in drawing order; empty unless
    /// [`Renderer::text_ranges`] asked.
    pub text_ranges: Vec<TextRangeBox>,
    /// Every group drawn apart for a build, in drawing order, and each shape's background, whose
    /// key names no group where the shape draws nothing under its words; empty unless
    /// [`Renderer::graphic_parts`] asked.
    pub graphic_parts: Vec<GraphicPartBox>,
}

/// Where a paragraph drawn in a group of its own ([`Renderer::text_ranges`]) stands: the
/// box an effect on the paragraph moves, turns and stretches it about.
#[derive(Clone, Debug, PartialEq)]
pub struct TextRangeBox {
    /// The key of the shape whose text the paragraph is in.
    pub shape: String,
    /// The paragraph, from 0.
    pub paragraph: usize,
    /// The key of the paragraph's group ([`paragraph_key`]).
    pub key: String,
    /// The box: across its lines' words, the bullet in and the spaces they end in left out,
    /// and from 1.3 em above its first baseline to 0.9 em below its last (the box PowerPoint
    /// 16.114 moves a paragraph by), in the body's layout px.
    pub frame: Rect,
    /// The map from the body's layout px to the page's px, where the words stand unmoved by
    /// an effect.
    pub to_page: Affine,
    /// The word or the letter the box is of ([`Renderer::text_units`]); `None` for the
    /// paragraph's own box.
    pub unit: Option<TextUnitPlace>,
}

/// A word or a letter of a paragraph drawn in a group of its own
/// ([`Renderer::text_units`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextUnitPlace {
    pub unit: TextUnit,
    /// Its place among its paragraph's units of that kind, from 0.
    pub index: usize,
    /// For a word, the part on its line: 0 for its first line, 1 for the next one a wrap
    /// carries it onto; 0 for a letter.
    pub part: usize,
}

/// The part an element is stated in: what its properties resolve through,
/// and the relationships its pictures and links are found in.
#[derive(Clone)]
pub struct Part<'a> {
    /// What a drawer reads an element's values through.
    inheritance: Rc<dyn Inheritance<'a> + 'a>,
    pub key: &'a str,
    pub rels: &'a [Relationship],
    /// True for the document's own part; a part whose elements are templates for others
    /// (a master's or a layout's placeholders) draws none of them.
    pub is_slide: bool,
}

impl<'a> Part<'a> {
    /// The part `key`, read through `inheritance`, its pictures and links found in `rels`.
    pub fn new(
        inheritance: Rc<dyn Inheritance<'a> + 'a>,
        key: &'a str,
        rels: &'a [Relationship],
        is_slide: bool,
    ) -> Self {
        Part {
            inheritance,
            key,
            rels,
            is_slide,
        }
    }

    /// This part with its pictures and links found in `rels`: shapes a frame holds, stated in
    /// a part of their own. They are the frame's part's own as the frame is: a template's frame
    /// drawn under a page's own draws a template's shapes.
    pub fn with_rels(&self, rels: &'a [Relationship]) -> Self {
        Part {
            rels,
            ..self.clone()
        }
    }

    /// This part with its elements' values read through `inheritance`.
    #[must_use]
    pub fn read_through(self, inheritance: Rc<dyn Inheritance<'a> + 'a>) -> Self {
        Part {
            inheritance,
            ..self
        }
    }

    /// The part's inheritance, which a drawer reads an element's values through.
    pub fn inheritance(&self) -> Rc<dyn Inheritance<'a> + 'a> {
        Rc::clone(&self.inheritance)
    }

    /// The relationships the pictures of a value from `source` are found through: this part's
    /// for what the element and the groups around it state, those of the part the inheritance
    /// took the value from for the others.
    pub fn rels_of(&self, source: Source<'a>) -> &'a [Relationship] {
        match source {
            Source::Own
            | Source::ListStyle
            | Source::FontRef
            | Source::Group
            | Source::Default(_) => self.rels,
            Source::TableStyle | Source::Inherited(_) | Source::Theme(_) => {
                self.inheritance.rels(source)
            }
        }
    }
}

/// What is left of what a page may take, and the picture files it has read
/// ([`Renderer::left`]).
#[derive(Clone)]
pub struct PageLeft {
    pictures: Rc<PagePictures>,
    parts: PageWork,
    words: PageWork,
    points: PageWork,
    models: PageWork,
    solids: PageWork,
    copies: PageWork,
}

/// The state of one page being drawn.
pub struct Renderer<'a> {
    /// The document's files and DrawingML parts the drawers read.
    pub resources: &'a dyn DrawingResources<'a>,
    /// Where the document's links go.
    pub links: &'a dyn LinkTargets,
    /// The language the document's text states by default, which text a drawer provides
    /// itself (a chart's display-unit label) is written in when nothing nearer states one.
    pub default_language: Option<&'a str>,
    /// What a line takes where nothing states it (its join).
    pub drawing_defaults: DrawingDefaults,
    /// The page's palette, which every element drawn on it resolves its
    /// colours in.
    pub palette: Palette,
    pub list: DisplayList,
    pub not_drawn: Vec<NotDrawn>,
    pub approximated: Vec<Approximated>,
    pub undrawn: Vec<Undrawn>,
    /// What the renderer does with what it does not draw yet. [`Unported::Report`] from
    /// [`Renderer::new`]: it is left out and named in [`Rendered::not_drawn`].
    pub unported: Unported,
    /// What the background painted, for a shape that shows the background
    /// through itself (`p:sp @useBgFill`); `None` for a picture background,
    /// which leaves such a shape unpainted.
    pub background: Option<Paint>,
    /// What text is drawn with; `None` when no fonts were given.
    pub text: Option<TextState<'a>>,
    /// The faces the list's glyph runs name.
    pub faces: Faces,
    /// What the product holds of the graphic frames' content, which the frame drawers draw
    /// through.
    pub frame_content: Option<&'a dyn FrameContent<'a>>,
    /// Whether the shapes being drawn are a diagram's drawing, whose text sets every line
    /// by its face's own line (`BodyProperties::face_lines`).
    pub in_diagram: bool,
    /// Whether text geometry is recorded ([`Rendered::text`], [`Rendered::item_breaks`]).
    /// `false` from [`Renderer::new`]: the drawing is the same, and nothing is recorded.
    pub records_text: bool,
    pub text_placed: Vec<PlacedText>,
    pub item_breaks: Vec<KeyedItemBreak>,
    /// Whether edit geometry is recorded ([`Rendered::elements`]). `false` from
    /// [`Renderer::new`]: the drawing is the same, and nothing is recorded.
    pub records_elements: bool,
    pub elements: Vec<ElementGeometry>,
    /// The crop of the picture drawn last with its key, until its record takes it.
    pub drawn_crop: Option<(String, PictureCrop)>,
    /// The language of the text the renderer provides itself, such as a chart's display-unit
    /// label. English from [`Renderer::new`] ([`UiLanguage::default`]).
    pub ui_language: UiLanguage,
    /// Whether a shape's paragraphs are drawn in keyed groups ([`paragraph_key`]). `false` from
    /// [`Renderer::new`]: a body's words are drawn in one group, which draws the same pixels.
    pub text_ranges: bool,
    /// Whether words and letters are grouped too ([`word_key`], [`letter_key`]). `false` from
    /// [`Renderer::new`]: no word or letter is grouped, which draws the same pixels.
    pub text_units: bool,
    pub range_boxes: Vec<TextRangeBox>,
    /// The one element drawn alone and the style it is drawn in: the shape tree is walked only
    /// down to it, and nothing else of the part is drawn.
    pub style: Option<(&'a str, &'a ElementStyle<'a>)>,
    /// The element drawn with edits not built yet.
    pub composing: Option<&'a Composing<'a>>,
    /// Whether chart parts ([`chart_point_key`]) and what a shape draws under its words
    /// ([`background_key`]) are drawn in keyed groups. `false` from [`Renderer::new`]: a chart
    /// and a shape are each drawn as one group, which draws the same pixels.
    pub graphic_parts: bool,
    pub part_boxes: Vec<GraphicPartBox>,
    /// Where the files the document's pictures link are read from. `None` from
    /// [`Renderer::new`]: a linked picture is drawn as unreachable, as a link no file answers is.
    pub linked: Option<&'a dyn LinkedSource>,
    /// What the groups being drawn cast their effects from.
    pub(crate) gathered: Gathered,
    /// Whether the page is drawn for an output of black and white alone, where a chart tells
    /// the fills it states no colour for apart by patterns. `false` from [`Renderer::new`].
    pub monochrome: bool,
    /// The tones a shape in a 3D scene takes before the scene lights it, in output that is not in
    /// the document's colours. `None` from [`Renderer::new`]: a shape keeps its colours.
    pub raised: Option<RaisedTones>,
    /// The picture files the page has read.
    pub pictures: Rc<PagePictures>,
    /// The guides and path commands left for the page's geometries.
    pub(crate) parts: PageWork,
    /// The characters left for the page's text.
    pub(crate) words: PageWork,
    /// The points left for the page's charts.
    pub(crate) points: PageWork,
    /// The work left for the page's 3D models.
    pub(crate) models: PageWork,
    /// The planes left for the page's solids, and for its lines moved in from an outline.
    pub solids: PageWork,
    /// What is left for the page's groups to copy for their effects.
    pub(crate) copies: PageWork,
}

impl<'a> Renderer<'a> {
    /// What is left for the rest of the page, which another renderer may go on with
    /// ([`Renderer::go_on_from`]).
    #[must_use]
    pub fn left(&self) -> PageLeft {
        PageLeft {
            pictures: Rc::clone(&self.pictures),
            parts: self.parts,
            words: self.words,
            points: self.points,
            models: self.models,
            solids: self.solids,
            copies: self.copies,
        }
    }

    /// Draws out of what is `left` of the page's amounts: elements of one page drawn by a renderer
    /// each take together what one page may.
    pub fn go_on_from(&mut self, left: PageLeft) {
        self.pictures = left.pictures;
        self.parts = left.parts;
        self.words = left.words;
        self.points = left.points;
        self.models = left.models;
        self.solids = left.solids;
        self.copies = left.copies;
    }

    /// The style the element keyed `key` is drawn in ([`Renderer::style`]); `None` for one
    /// drawn as the document states it.
    pub(crate) fn style_of(&self, key: &str) -> Option<&'a ElementStyle<'a>> {
        self.style.filter(|(k, _)| *k == key).map(|(_, s)| s)
    }

    /// The edits not built yet the words of the element keyed `key` (of its table cell
    /// `cell`) are drawn with ([`Renderer::composing`]); `None` for words drawn as stated.
    pub fn composing_of(
        &self,
        key: &str,
        cell: Option<(usize, usize)>,
    ) -> Option<&'a [Composed<'a>]> {
        self.composing
            .filter(|c| c.key == key && c.cell == cell)
            .map(|c| c.edits)
    }

    /// The edits not built yet of the element keyed `key`'s own body when the build fits its
    /// text ([`Composing::refit`]); `None` otherwise.
    pub(crate) fn refitting(&self, key: &str) -> Option<&'a [Composed<'a>]> {
        self.composing
            .filter(|c| c.refit && c.key == key && c.cell.is_none())
            .map(|c| c.edits)
    }

    /// The frame and the crop not built yet the picture keyed `key` is drawn with
    /// ([`Composing::crop`]); `None` for one drawn as the document states it.
    pub(crate) fn crop_shown(&self, key: &str) -> Option<CropShown> {
        self.composing.filter(|c| c.key == key)?.crop
    }

    /// Whether the element keyed `key` is drawn: every element, or with an element drawn alone
    /// ([`Renderer::style`]) that element and the groups holding it.
    pub fn draws(&self, key: &str) -> bool {
        self.style.is_none_or(|(only, _)| {
            only == key
                || only
                    .strip_prefix(key)
                    .is_some_and(|rest| rest.starts_with('.'))
        })
    }

    /// What the fills and lines of `part` are read against.
    pub fn paints<'p>(&'p self, part: &Part<'a>) -> Paints<'p> {
        Paints {
            palette: &self.palette,
            rels: part.rels,
            resources: self.resources,
            linked: self.linked,
            pictures: &self.pictures,
        }
    }

    /// Records that `what` of the element `key` was left out, or refuses the
    /// page when the caller asked for every feature.
    pub fn not_drawn(&mut self, key: &str, what: &'static str) -> Result<(), RenderError> {
        match self.unported {
            Unported::Report => {
                self.not_drawn.push(NotDrawn {
                    key: key.to_owned(),
                    what,
                });
                Ok(())
            }
            Unported::Refuse => Err(RenderError::NotImplemented(what)),
        }
    }

    /// Records where the characters of a body drawn in the element `key`
    /// (in table cell `cell`) stand, `at` mapping its frame into the space
    /// inside the element's group, and what its paragraphs' breaks need;
    /// `own_part` false for the words of a template drawn under the part's.
    pub fn record_text(
        &mut self,
        key: &str,
        cell: Option<(usize, usize)>,
        at: Affine,
        geometry: BodyGeometry,
        own_part: bool,
    ) {
        self.item_breaks.extend(
            geometry
                .item_breaks
                .into_iter()
                .map(|finding| KeyedItemBreak {
                    key: key.to_owned(),
                    cell,
                    finding,
                }),
        );
        self.text_placed.push(PlacedText {
            key: key.to_owned(),
            cell,
            at,
            writing: geometry.edit.writing(),
            boxes: geometry.boxes,
            body: geometry.edit,
            own_part,
        });
    }

    /// Records what edit mode knows of an element whose model value `walk` walks, when edit
    /// geometry is asked for.
    pub fn record_element(&mut self, element: Record<'_>, walk: Walk<'_>, cells: Vec<CellFrame>) {
        if !self.records_elements {
            return;
        }
        if let Some(e) = record(element, preserved(walk), cells) {
            self.elements.push(e);
        }
    }

    /// Marks the record of the element `key` as holding content kept as written: an element
    /// read from the `mc:Fallback` of alternate content whose `mc:Choice` is kept as written.
    pub fn record_kept(&mut self, key: &str) {
        if let Some(e) = self.elements.iter_mut().rev().find(|e| e.key == key) {
            e.preserved = true;
        }
    }

    /// Marks the record of the element `key` as painting its inside: the page draws a picture
    /// there that is no element of its own.
    pub fn record_painted(&mut self, key: &str) {
        if let Some(e) = self.elements.iter_mut().rev().find(|e| e.key == key) {
            e.fills = true;
        }
    }

    /// Attaches the frame of the text warp drawn in the element `key` to its record.
    pub(crate) fn record_warp(&mut self, key: &str, warp: Option<WarpFrame>) {
        if let Some(warp) = warp
            && let Some(e) = self.elements.iter_mut().rev().find(|e| e.key == key)
        {
            e.warp = Some(warp);
        }
    }

    /// Attaches the crop of the picture drawn as `key` to its record, when the picture
    /// drawn last was that one.
    pub fn record_crop(&mut self, key: &str) {
        let Some((drawn, crop)) = self.drawn_crop.take() else {
            return;
        };
        if drawn == key
            && let Some(e) = self.elements.iter_mut().rev().find(|e| e.key == key)
        {
            e.crop = Some(crop);
        }
    }

    /// Marks the record of the shape `key` as filled with a picture laid as `laid` says, the crop
    /// commands taking it with `crop`.
    pub(crate) fn record_picture_fill(
        &mut self,
        key: &str,
        (laid, crop): (FilledPicture, Option<PictureCrop>),
    ) {
        if let Some(e) = self.elements.iter_mut().rev().find(|e| e.key == key) {
            (e.picture_fill, e.crop) = (Some(laid), crop);
        }
    }

    /// The geometry the element `key` states or inherits, its rectangle where it states none. It
    /// is taken from what the page's geometries may state together: an element past that is
    /// drawn as its box.
    pub fn geometry(
        &mut self,
        key: &str,
        stated: Option<&a::ShapePropertiesChoiceChoice>,
    ) -> Geometry {
        let (geometry, held) = Geometry::within(&mut self.parts, stated);
        if !held {
            self.approximated(key, GEOMETRY_PAST_PAGE);
        }
        geometry
    }

    /// Records that `what` of the element `key` was drawn approximately.
    pub fn approximated(&mut self, key: &str, what: &'static str) {
        self.approximated.push(Approximated {
            key: key.to_owned(),
            what,
        });
    }

    /// Records that `what` of the element `key` is drawn as nothing, as PowerPoint draws it.
    pub(crate) fn undrawn(&mut self, key: &str, what: &'static str) {
        self.undrawn.push(Undrawn {
            key: key.to_owned(),
            what,
        });
    }

    /// Puts on `group`, the group an element of `part` is drawn in, where a press on it and the
    /// pointer coming onto it go, as the element's non-visual properties `of` state them.
    pub fn link_group(&self, group: &mut Group, of: &NonVisual<'_>, part: &Part<'_>) {
        let link = |stated| carried_link(self.links, stated, part.rels);
        group.link = link(of.click);
        group.hover = link(of.hover);
    }

    /// Each of `notes` recorded through [`Renderer::not_drawn`].
    pub fn notes(&mut self, key: &str, notes: Vec<&'static str>) -> Result<(), RenderError> {
        notes
            .into_iter()
            .try_for_each(|what| self.not_drawn(key, what))
    }
}

impl<'a> Renderer<'a> {
    /// A renderer drawing into `list` with `palette`, the fields printing
    /// as on the page `fields` names.
    /// A renderer drawing into `list` in `palette`, its text drawn with `text`: the document's
    /// files and parts are read through `resources`, its links through `links`, and the text a
    /// drawer provides itself written in `default_language` when nothing nearer states one.
    /// It records nothing beyond the drawing and reports what it does not draw yet; the caller
    /// sets what else it asks on the renderer's fields.
    pub fn new(
        resources: &'a dyn DrawingResources<'a>,
        links: &'a dyn LinkTargets,
        default_language: Option<&'a str>,
        drawing_defaults: DrawingDefaults,
        (palette, list): (Palette, DisplayList),
        text: Option<TextState<'a>>,
    ) -> Self {
        Renderer {
            resources,
            links,
            default_language,
            drawing_defaults,
            palette,
            list,
            not_drawn: Vec::new(),
            approximated: Vec::new(),
            undrawn: Vec::new(),
            unported: Unported::default(),
            background: None,
            text,
            faces: Faces::default(),
            frame_content: None,
            in_diagram: false,
            records_text: false,
            text_placed: Vec::new(),
            item_breaks: Vec::new(),
            records_elements: false,
            elements: Vec::new(),
            drawn_crop: None,
            ui_language: UiLanguage::default(),
            text_ranges: false,
            text_units: false,
            range_boxes: Vec::new(),
            style: None,
            composing: None,
            graphic_parts: false,
            part_boxes: Vec::new(),
            linked: None,
            gathered: Gathered::default(),
            monochrome: false,
            raised: None,
            pictures: Rc::default(),
            parts: PageWork::new(PAGE_PARTS),
            words: PageWork::new(PAGE_CHARACTERS),
            points: PageWork::new(PAGE_POINTS),
            models: PageWork::new(model3d::PAGE),
            solids: PageWork::new(PAGE_PLANES),
            copies: PageWork::new(PAGE_COPIES),
        }
    }

    /// Whether parts of an element are drawn in groups of their own.
    pub(crate) fn draws_parts(&self) -> bool {
        self.text_ranges || self.graphic_parts
    }

    /// The drawing of `items`, checked.
    pub fn finish(mut self, mut items: Vec<Item>) -> Result<Rendered, RenderError> {
        self.svg_fonts();
        if self.draws_parts() {
            keyed_once(&mut items)?;
        }
        self.list.items = items;
        self.list.validate()?;
        Ok(Rendered {
            list: self.list,
            faces: self.faces,
            not_drawn: self.not_drawn,
            approximated: self.approximated,
            undrawn: self.undrawn,
            text: self.text_placed,
            item_breaks: self.item_breaks,
            elements: self.elements,
            text_ranges: self.range_boxes,
            graphic_parts: self.part_boxes,
        })
    }
}

impl Renderer<'_> {
    /// Every SVG picture of the list with its text's families resolved through the document's
    /// fonts, and the faces they resolve to in the face table ([`crate::svg_fonts`]); no
    /// change when no fonts were given.
    fn svg_fonts(&mut self) {
        let Some(text) = self.text.as_ref() else {
            return;
        };
        let resolver = text.fonts.resolver;
        let mut faces: Vec<Arc<FontFace>> = Vec::new();
        self.list.replace_images(|image| {
            if !image.format.is_svg() {
                return None;
            }
            let rewritten = with_families(&image.bytes, |families| {
                // A family the picture names is asked as the document's own; the face a generic
                // family stands for, or the default, is the renderer's choice and is asked as
                // one, so no face installed on the machine answers it.
                let renderers = ChosenFaces::all(resolver);
                let lookups = |name: &str| -> &dyn FontResolver {
                    if families.iter().any(|f| f.eq_ignore_ascii_case(name)) {
                        resolver
                    } else {
                        &renderers
                    }
                };
                // One lookup of the picture's own candidates: a family whose file has not
                // arrived is one the page waits for ([`FontWalk`]).
                let family = {
                    let _walk = FontWalk::start();
                    chosen(families, |name| lookups(name).resolve(name).is_some())
                };
                let lookup = lookups(family);
                // Asked as a run's candidate through the chain text is drawn with, so a
                // family the picture names that another face draws is reported as text's is.
                let face = match requested_family(families) {
                    Some(requested) => {
                        let step = if family.eq_ignore_ascii_case(requested) {
                            FontStep::Supplied
                        } else if families.iter().any(|f| f.eq_ignore_ascii_case(family)) {
                            FontStep::Listed
                        } else {
                            FontStep::System
                        };
                        resolver.resolve_candidate(requested, family, step)?
                    }
                    None => lookup.resolve(family)?,
                };
                for style in STYLES {
                    let styled =
                        resolve_styled(lookup, family, style).unwrap_or_else(|| face.clone());
                    if !faces.iter().any(|f| f.same_face(&styled)) {
                        faces.push(styled);
                    }
                }
                face.family_name()
            });
            match rewritten {
                Cow::Owned(bytes) => Some(ImageData {
                    bytes: Arc::from(bytes.as_slice()),
                    ..image.clone()
                }),
                Cow::Borrowed(_) => None,
            }
        });
        for face in &faces {
            // Past `u32::MAX` faces the face is left out and its text falls back.
            let _ = self.faces.id_of(&mut self.list, face);
        }
    }
}

/// The four styles an SVG picture's text may ask of a family.
const STYLES: [FontStyle; 4] = [
    FontStyle {
        bold: false,
        italic: false,
    },
    FontStyle {
        bold: true,
        italic: false,
    },
    FontStyle {
        bold: false,
        italic: true,
    },
    FontStyle {
        bold: true,
        italic: true,
    },
];

/// Where an element is drawn: the map from its parent's space to the page,
/// the groups it is in (nearest first, for `a:grpFill`), and the inverse of
/// the enclosing groups' scale, which a line's width is multiplied by since
/// PowerPoint draws it at its stated width whatever a group's `chExt` to
/// `ext` ratio.
#[derive(Clone)]
pub struct Place<'a> {
    pub to_page: Affine,
    pub ancestors: Vec<ElementView<'a>>,
    pub stroke_scale: f64,
    /// The 3D scene of the nearest group stating one (`p:grpSpPr/a:scene3d`),
    /// which every shape inside it is seen through.
    pub scene: Option<GroupScene>,
    /// Whether the effects of the nearest group stating some are cast from all of its children
    /// together ([`Renderer::enter_group`]), so that no child draws them itself.
    pub grouped: bool,
}

/// A group's 3D scene and the group's centre on the page, which its camera
/// turns the group's shapes about.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupScene {
    pub scene: SceneSpec,
    pub centre: (f64, f64),
}

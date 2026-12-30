//! What every part of an extended chart is drawn with: its defaults resolved against the
//! theme, its text, its fills and lines, the boxes around its texts, and the chart space.

use typecore_color::{Hsl, ResolvedColor, Rgb};
use typecore_draw::{Item, Path};
use typecore_model::chart::ShapeLook;
use typecore_model::chartex::{ChartExAxis, ChartExData, ChartExOffset};
use typecore_model::resolve::{Fill, Theme};
use typecore_model::schema::a;
use typecore_text::chart::{
    ChartText, TextLook, stated_bold, stated_color, stated_face, stated_faces, stated_size_pt,
};
use typecore_text::drawn::{label::Anchor, label::LabelRun, label::line_width};
use typecore_units::float::det_powi;

use crate::chart::context::Env;
use crate::chart::paint::{circle, line_or, plain_line, rect_path, segment};
use crate::chart::scale::Rect;
use crate::chart::text::UNSTATED_BODY_FACE;
use crate::error::RenderError;
use crate::spec::line::Cap;
use crate::spec::{FillSpec, OutlineSpec};

/// Px per pt at 96 dpi.
pub(super) const PX_PER_PT: f64 = 96.0 / 72.0;
/// Axis tick labels and data labels stating no size: 7.92 pt in the export (font matrix 33
/// at 0.24 pt a unit), `sales-dashboard#1`.
pub(super) const LABEL_PT: f64 = 7.92;
/// Legend entries stating no size: 8.88 pt (matrix 37), same document; axis titles and units
/// labels stating none are drawn at the same size (`chartex-drawing`, `titles`).
pub(super) const LEGEND_PT: f64 = 8.88;
/// What an axis title or a units label typed as `cx:rich` is drawn in where its runs state
/// nothing (`chartex-drawing`, `titles`).
const RICH_PT: f64 = 18.0;
const RICH_FACE: &str = "Arial";
/// The faces an extended chart's text falls back to that are the renderer's choice, not the
/// document's: [`RICH_FACE`] and [`UNSTATED_BODY_FACE`], each unless the theme's minor font or a
/// text body of the chart states it (`crate::chart::text::chosen_faces` for a chart).
pub(super) fn chosen_faces(schemes: &Theme<'_>, data: &ChartExData<'_>) -> Vec<&'static str> {
    let mut bodies: Vec<&a::TextBody> = Vec::new();
    bodies.extend(data.text_properties);
    if let Some(title) = data.title.as_ref() {
        bodies.extend(title.text_properties);
    }
    if let Some(legend) = data.legend.as_ref() {
        bodies.extend(legend.text_properties);
    }
    for axis in &data.axes {
        bodies.extend(axis.text_properties);
        if let Some(title) = axis.title.as_ref() {
            bodies.extend(title.rich);
            bodies.extend(title.text_properties);
        }
        if let Some(units) = axis.units_label.as_ref() {
            bodies.extend(units.rich);
            bodies.extend(units.text_properties);
        }
    }
    for series in &data.series {
        if let Some(labels) = series.data_labels.as_ref() {
            bodies.extend(labels.format.text_properties);
            bodies.extend(labels.points.values().filter_map(|f| f.text_properties));
        }
    }
    let mut stated: Vec<String> = bodies
        .into_iter()
        .flat_map(|body| stated_faces(schemes, body))
        .collect();
    stated.extend(data.theme.minor_font.iter().cloned());
    [RICH_FACE, UNSTATED_BODY_FACE]
        .into_iter()
        .filter(|face| !stated.iter().any(|s| s.eq_ignore_ascii_case(face)))
        .collect()
}

/// Calibri's ascent and descent per em, which place a line of chart text in the box
/// PowerPoint lays it out in: a label's bounding box in the export is 1.221 em tall with
/// its baseline 0.952 em from the top.
const ASCENT_EM: f64 = 0.952;
const DESCENT_EM: f64 = 0.269;
/// Gridlines, axis lines, outlines and the chart space border: 0.75 pt.
pub(super) const LINE_PX: f64 = 0.75 * PX_PER_PT;

/// The height of a line of text set at `size_px`.
pub(super) fn line_height(size_px: f64) -> f64 {
    (ASCENT_EM + DESCENT_EM) * size_px
}

/// The baseline that centres a line set at `size_px` on `center_y`.
pub(super) fn centred_baseline(center_y: f64, size_px: f64) -> f64 {
    center_y + (ASCENT_EM - DESCENT_EM) / 2.0 * size_px
}

/// The ascent of a line set at `size_px`.
pub(super) fn ascent(size_px: f64) -> f64 {
    ASCENT_EM * size_px
}

/// The pixels a title or a legend a person moved stands from its place: `cx:offset`
/// states inches, 96 px each.
pub(super) fn offset_px(offset: ChartExOffset) -> (f64, f64) {
    (offset.left * 96.0, offset.top * 96.0)
}

/// A text with the box `cx:spPr` draws around it: an axis title or a units label.
pub(super) struct BoxedText<'s> {
    pub look: TextLook,
    pub text: String,
    pub frame: ShapeLook<'s>,
    pub offset: ChartExOffset,
}

/// A rectangle of the frame being laid out, which the chart's parts take room from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Area {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Area {
    pub fn right(&self) -> f64 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f64 {
        self.y + self.h
    }

    /// The area with `top` px taken off its top.
    pub fn cut_top(&mut self, top: f64) {
        let top = top.clamp(0.0, self.h.max(0.0));
        self.y += top;
        self.h -= top;
    }

    /// The area with `bottom` px taken off its bottom.
    pub fn cut_bottom(&mut self, bottom: f64) {
        self.h = (self.h - bottom.max(0.0)).max(0.0);
    }

    pub fn cut_left(&mut self, left: f64) {
        let left = left.clamp(0.0, self.w.max(0.0));
        self.x += left;
        self.w -= left;
    }

    pub fn cut_right(&mut self, right: f64) {
        self.w = (self.w - right.max(0.0)).max(0.0);
    }
}

/// One legend entry: its swatch and its text.
pub(super) struct LegendEntry {
    pub fill: FillSpec,
    pub text: String,
}

/// An extended chart's data with what it is drawn against.
#[derive(Clone, Copy)]
pub(super) struct Look<'d, 'a, 'e> {
    pub data: &'d ChartExData<'a>,
    pub env: &'d Env<'e>,
    /// The frame's width and height, px.
    pub frame: (f64, f64),
}

impl Look<'_, '_, '_> {
    /// The `n`th automatic colour: the accents in order, darkened by a quarter on each pass
    /// past the sixth.
    pub fn accent(&self, n: usize) -> ResolvedColor {
        let accents = &self.data.theme.accents;
        let base = accents
            .get(n % accents.len().max(1))
            .copied()
            .unwrap_or(Rgb::new(0, 0, 0));
        let pass = n / 6;
        if pass == 0 {
            return ResolvedColor::opaque(base);
        }
        let mut hsl = Hsl::from_rgb(base);
        hsl.l *= det_powi(0.75, i32::try_from(pass).unwrap_or(i32::MAX));
        ResolvedColor::opaque(hsl.to_rgb())
    }

    /// `tx1` at the luminance PowerPoint draws chart text and lines in.
    fn text_tint(&self, modulation: f64, offset: f64) -> ResolvedColor {
        let mut hsl = Hsl::from_rgb(self.data.theme.text);
        hsl.l = (hsl.l * modulation + offset).clamp(0.0, 1.0);
        ResolvedColor::opaque(hsl.to_rgb())
    }

    /// Text: `tx1` at `lumMod 65 lumOff 35` (595959 of black).
    pub fn label_color(&self) -> ResolvedColor {
        self.text_tint(0.65, 0.35)
    }

    /// Gridlines and the chart space border: `tx1` at `lumMod 15 lumOff 85` (D9D9D9).
    pub fn line_color(&self) -> ResolvedColor {
        self.text_tint(0.15, 0.85)
    }

    /// `tx1` itself: a waterfall's connector lines (`sales-dashboard#1`, 000000 at
    /// 2.25 pt).
    pub fn text_color(&self) -> ResolvedColor {
        ResolvedColor::opaque(self.data.theme.text)
    }

    /// `bg1`: the chart space's fill and the line every series shape is outlined with
    /// (`sales-dashboard#1`: bars, treemap tiles, sunburst segments and box whiskers all
    /// stroked FFFFFF 0.75 pt).
    pub fn background(&self) -> ResolvedColor {
        ResolvedColor::opaque(self.data.theme.background)
    }

    /// The look of text whose own properties are `body`: the size it states, else the
    /// chart's text properties', else `default_pt`; the face it states, else the chart's,
    /// else the theme's minor face; its stated weight; its stated colour, else `color`.
    pub fn text_look(
        &self,
        body: Option<&a::TextBody>,
        default_pt: f64,
        color: ResolvedColor,
    ) -> Result<TextLook, RenderError> {
        let schemes = &self.env.schemes;
        let chart = self.data.text_properties;
        let face = stated_face(schemes, body)
            .or_else(|| stated_face(schemes, chart))
            .or_else(|| self.data.theme.minor_font.clone())
            .unwrap_or_else(|| UNSTATED_BODY_FACE.to_owned());
        Ok(TextLook {
            size_pt: stated_size_pt(body)
                .or_else(|| stated_size_pt(chart))
                .unwrap_or(default_pt),
            face: Some(face),
            ea_face: self.data.theme.minor_font_ea.clone(),
            bold: stated_bold(body).unwrap_or(false),
            italic: false,
            underline: false,
            color: stated_color(&self.env.palette, body)?.unwrap_or(color),
            lang: None,
        })
    }

    /// The look of a label (a tick, data or category label) stating `body`.
    pub fn label_look(&self, body: Option<&a::TextBody>) -> Result<TextLook, RenderError> {
        self.text_look(body, LABEL_PT, self.label_color())
    }

    /// How far `text` advances in `look`, px.
    pub fn width(&self, look: &TextLook, text: &str) -> f64 {
        line_width(
            self.env.measurer,
            &[LabelRun {
                text: text.to_owned(),
                props: look.props(),
            }],
        )
    }

    /// `text` in `look` with its baseline at `(x, baseline)`, placed as `anchor` says.
    pub fn text(
        &self,
        look: &TextLook,
        text: &str,
        (x, baseline): (f64, f64),
        anchor: Anchor,
    ) -> Result<Vec<Item>, RenderError> {
        if text.is_empty() {
            return Ok(Vec::new());
        }
        let text = ChartText {
            lines: vec![vec![look.run(text)]],
        };
        self.env.text(&text, (x, baseline), anchor, None)
    }

    /// The fill a series shape stating `look` draws with: what it states, else
    /// `automatic`.
    pub fn fill_of(
        &self,
        look: &ShapeLook<'_>,
        automatic: ResolvedColor,
    ) -> Result<FillSpec, RenderError> {
        match look.fill {
            None | Some(Fill::Group) => Ok(FillSpec::Solid(automatic)),
            Some(fill) => Ok(self.env.fill(Some(fill))?.unwrap_or(FillSpec::None)),
        }
    }

    /// The line a series shape stating `look` is outlined with: what it states, else `bg1`
    /// at 0.75 pt; a line of no fill draws none.
    pub fn outline_of(&self, look: &ShapeLook<'_>) -> Result<Option<OutlineSpec>, RenderError> {
        let outline = self.env.outline(look.line)?;
        Ok(line_or(outline.as_ref(), self.background(), LINE_PX))
    }

    /// A rectangle filled and outlined; nothing where both draw nothing.
    pub fn rect(
        &self,
        (x, y, w, h): (f64, f64, f64, f64),
        fill: &FillSpec,
        line: Option<&OutlineSpec>,
    ) -> Result<Option<Item>, RenderError> {
        let path = rect_path(Rect::new(x, y, w.max(0.0), h.max(0.0)))?;
        self.path(path, Some(fill), line)
    }

    /// `path` filled and outlined, its line exactly as wide as it states; nothing where both
    /// draw nothing.
    pub fn path(
        &self,
        path: Path,
        fill: Option<&FillSpec>,
        line: Option<&OutlineSpec>,
    ) -> Result<Option<Item>, RenderError> {
        self.env.path_item_as_stated(path, fill, line)
    }

    /// A circle of radius `radius` about `(cx, cy)`, filled and outlined.
    pub fn dot(
        &self,
        (cx, cy): (f64, f64),
        radius: f64,
        fill: &FillSpec,
        line: Option<&OutlineSpec>,
    ) -> Result<Option<Item>, RenderError> {
        self.path(circle(cx, cy, radius)?, Some(fill), line)
    }

    /// The segment from `from` to `to` stroked in `color`, `width` px wide, with `cap`.
    pub fn line(
        &self,
        from: (f64, f64),
        to: (f64, f64),
        color: ResolvedColor,
        width: f64,
        cap: Option<Cap>,
    ) -> Result<Option<Item>, RenderError> {
        let mut stroke = plain_line(color, width);
        stroke.cap = cap;
        let path = segment(from.0, from.1, to.0, to.1)?;
        self.path(path, None, Some(&stroke))
    }

    /// The segment from `from` to `to` stroked with `line`.
    pub fn stroke(
        &self,
        from: (f64, f64),
        to: (f64, f64),
        line: &OutlineSpec,
    ) -> Result<Option<Item>, RenderError> {
        let path = segment(from.0, from.1, to.0, to.1)?;
        self.path(path, None, Some(line))
    }

    /// The box `look` states around the rectangle `(x, y, w, h)`: its fill and its line,
    /// nothing where it states neither.
    pub fn text_box(
        &self,
        look: &ShapeLook<'_>,
        (x, y, w, h): (f64, f64, f64, f64),
    ) -> Result<Option<Item>, RenderError> {
        if look.fill.is_none() && look.line.is_none() {
            return Ok(None);
        }
        let fill = self.env.fill(look.fill)?.unwrap_or(FillSpec::None);
        let line = self
            .env
            .drawn_outline(look.line)?
            .and_then(|o| line_or(Some(&o), self.line_color(), LINE_PX));
        self.rect((x, y, w, h), &fill, line.as_ref())
    }

    /// The title `axis` states, in its look: unstated text properties draw it 8.88 pt in the
    /// label grey (`chartex-drawing`, `titles`). `None` for an axis with no title or one of
    /// no text.
    pub fn axis_title<'s>(
        &self,
        axis: Option<&ChartExAxis<'s>>,
    ) -> Result<Option<BoxedText<'s>>, RenderError> {
        let Some(title) = axis.and_then(|a| a.title.as_ref()) else {
            return Ok(None);
        };
        let look = match title.rich {
            Some(body) => self.rich_look(body)?,
            None => self.text_look(title.text_properties, LEGEND_PT, self.label_color())?,
        };
        Ok(Some(BoxedText {
            look,
            text: title.text.clone(),
            frame: title.look,
            offset: title.offset,
        }))
    }

    /// The look of an axis title or a units label typed as `body` (`cx:rich`): what its runs
    /// state, else 18 pt Arial in `tx1`, whatever the element's `cx:txPr` and the theme say.
    /// PowerPoint 16.114 drew rich titles stating no size 18 pt ArialMT black over a
    /// `cx:txPr` of 12 pt, and one whose run stated 12 pt at 12 pt (`chartex-drawing`,
    /// `titles` and `units`).
    pub fn rich_look(&self, body: &a::TextBody) -> Result<TextLook, RenderError> {
        let body = Some(body);
        Ok(TextLook {
            size_pt: stated_size_pt(body).unwrap_or(RICH_PT),
            face: Some(
                stated_face(&self.env.schemes, body).unwrap_or_else(|| RICH_FACE.to_owned()),
            ),
            ea_face: self.data.theme.minor_font_ea.clone(),
            bold: stated_bold(body).unwrap_or(false),
            italic: false,
            underline: false,
            color: stated_color(&self.env.palette, body)?.unwrap_or_else(|| self.text_color()),
            lang: None,
        })
    }

    /// `text` in its box: level, centred on `x` with the box's top at `y`; or turned to read
    /// upwards (`turned`), its box's left at `x` and centred on `y`. A moved text stands
    /// its offset away, kept inside the frame (`chartex-drawing`, `risky-offset`: a
    /// category title moved half an inch down stopped at the frame's bottom edge).
    pub fn boxed_text(
        &self,
        text: &BoxedText<'_>,
        (x, y): (f64, f64),
        turned: bool,
    ) -> Result<Vec<Item>, RenderError> {
        let size = text.look.size_pt * PX_PER_PT;
        let (along, across) = (self.width(&text.look, &text.text), line_height(size));
        let (w, h) = if turned {
            (across, along)
        } else {
            (along, across)
        };
        let (left, top) = if turned {
            (x, y - along / 2.0)
        } else {
            (x - along / 2.0, y)
        };
        let (dx, dy) = offset_px(text.offset);
        let (fw, fh) = self.frame;
        let left = (left + dx).min(fw - w).max(0.0);
        let top = (top + dy).min(fh - h).max(0.0);
        let mut out = Vec::new();
        out.extend(self.text_box(&text.frame, (left, top, w, h))?);
        if turned {
            out.extend(self.turned_text(&text.look, &text.text, (left + ascent(size), top + h))?);
        } else {
            out.extend(self.text(
                &text.look,
                &text.text,
                (left + w / 2.0, top + ascent(size)),
                Anchor::Middle,
            )?);
        }
        Ok(out)
    }

    /// A data label: `text` in `look` on the box `frame` states, the label's box `w` by `h`
    /// at `(left, top)` and the text starting at its left on the baseline.
    pub fn data_label(
        &self,
        frame: &ShapeLook<'_>,
        look: &TextLook,
        text: &str,
        (left, top, w, h): (f64, f64, f64, f64),
    ) -> Result<Vec<Item>, RenderError> {
        let mut out = Vec::new();
        out.extend(self.text_box(frame, (left, top, w, h))?);
        out.extend(self.text(
            look,
            text,
            (left, top + ascent(look.size_pt * PX_PER_PT)),
            Anchor::Start,
        )?);
        Ok(out)
    }

    /// `text` reading upwards from `(baseline_x, start_y)`.
    pub fn turned_text(
        &self,
        look: &TextLook,
        text: &str,
        (baseline_x, start_y): (f64, f64),
    ) -> Result<Vec<Item>, RenderError> {
        if text.is_empty() {
            return Ok(Vec::new());
        }
        let chart_text = ChartText {
            lines: vec![vec![look.run(text)]],
        };
        self.env.text(
            &chart_text,
            (baseline_x, start_y),
            Anchor::Start,
            Some((-90.0, baseline_x, start_y)),
        )
    }

    /// The chart space: `bg1` behind a 0.75 pt border of the line colour unless the space
    /// states its own.
    pub fn space(&self, w: f64, h: f64) -> Result<Option<Item>, RenderError> {
        let space = &self.data.space;
        let fill = self.fill_of(space, self.background())?;
        let line = match space.line {
            Some(_) => self.outline_of(space)?,
            None => Some(plain_line(self.line_color(), LINE_PX)),
        };
        self.rect((0.0, 0.0, w, h), &fill, line.as_ref())
    }
}

/// The inside edges of the chart space the plot and its labels are laid out within, in px
/// from the frame: the leftmost tick label starts 6 px in, the plot ends 9.9 px short of
/// the right edge, the bottom tick labels end 7.4 px above the bottom, and the title starts
/// 7 px down (`sales-dashboard#1`, all six charts).
pub(super) const PAD_LEFT: f64 = 6.0;
pub(super) const PAD_RIGHT: f64 = 9.9;
pub(super) const PAD_TOP: f64 = 7.0;
pub(super) const PAD_BOTTOM: f64 = 7.4;

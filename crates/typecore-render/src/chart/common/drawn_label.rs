//! One data label as it is drawn: its lines broken to the room they have, the box they take, where that
//! stands against the mark it names, and the leader line back to the mark.

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{Affine, Group, Item, Path, PathBuilder};
use typecore_model::chart::stated_turn;
use typecore_text::chart::ChartText;
use typecore_text::drawn::label::Anchor;

use super::breaks::most_that_fit;
use super::label_key::LabelKey;
use super::labels::PointLabel;
use super::pt_px;
use crate::chart::context::Chart;
use crate::chart::label_place::{
    Host, LINES_DROP, LabelBox, LabelGeom, LeaderWay, Outside, Placed, SliceLeader, place,
};
use crate::chart::paint::{line_or, segment};
use crate::chart::scale::{Rect, resolve_layout};
use crate::chart::text::measured;
use crate::error::RenderError;

/// A leader line's colour and width where `c:leaderLines` states none: black at 0.5 pt, as
/// PowerPoint 16.113 for Mac drew a pie's (`chart-text.pptx` slide 13); the leader line of
/// a label of any other chart grey at 0.75 px.
const LEADER_LINE: Rgb = Rgb::new(0, 0, 0);
const LEADER_LINE_PX: f64 = 0.67;
const OTHER_LEADER_LINE: Rgb = Rgb::new(0xA6, 0xA6, 0xA6);
const OTHER_LEADER_LINE_PX: f64 = 0.75;
/// The length of the level stroke, px.
const LEADER_TAIL: f64 = 6.1;

/// How close a label's box may stand to the chart frame's edge, px.
const LABEL_FRAME_MARGIN: f64 = 1.5;

/// The share of the chart's width a label's line may take before it wraps, less
/// [`LABEL_WRAP_MARGIN`] px.
const LABEL_WRAP_SHARE: f64 = 0.2;
const LABEL_WRAP_MARGIN: f64 = 5.0;

/// From a label's text box to the box a fill or an outline draws, px: 4 each side, 2.65
/// above and 1.35 below (`chart-text.pptx` slide 14).
const LABEL_BOX_PAD_X: f64 = 4.0;
const LABEL_BOX_PAD_TOP: f64 = 2.65;
const LABEL_BOX_PAD_BOTTOM: f64 = 1.35;

/// `line` broken after the last space that keeps each piece within `limit` px; a word wider
/// than that stays whole on a line of its own.
fn wrap_label_line(line: &str, limit: f64, measure: &dyn Fn(&str) -> f64) -> Vec<String> {
    // Of spaces in a row, each but the first ends a word of no letters.
    let words: Vec<&str> = line.split(' ').collect();
    let mut left = &words[..];
    let mut out = Vec::new();
    loop {
        // A line begins with a letter; spaces with none after them are a line of their own.
        let spaces = left.iter().take_while(|word| word.is_empty()).count();
        left = &left[spaces..];
        let Some(after_first) = left.len().checked_sub(1) else {
            out.push(String::new());
            return out;
        };
        let fits = |more: usize| measure(&left[..=more].join(" ")) <= limit;
        let (line, after) = left.split_at(most_that_fit(after_first, fits) + 1);
        out.push(line.join(" "));
        if after.is_empty() {
            return out;
        }
        left = after;
    }
}

/// A point's label laid out: what it draws and where it stands.
pub(crate) struct LaidLabel<'e> {
    label: PointLabel<'e>,
    host: Host,
    /// Its lines, whose characters the page has given.
    text: ChartText,
    text_width: f64,
    key: Option<LabelKey>,
    geom: LabelGeom,
    /// Where the label's position alone stands its text.
    stated: (f64, f64),
    at: Placed,
    /// A layout of its own took the label from there.
    moved: bool,
    /// The leader line to the place the label was taken to so that it lies over no other.
    line: Option<LeaderWay>,
}

impl<'e> LaidLabel<'e> {
    /// `text` as the label of a point at `host`, where its `c:dLblPos` puts it ([`place`]), honouring the
    /// `c:layout` that moved it; `None` where the page has no characters left for it.
    pub(crate) fn of(
        chart: &Chart<'_, '_>,
        label: PointLabel<'e>,
        text: &str,
        (host, key_color): (Host, ResolvedColor),
        chart_size: (f64, f64),
    ) -> Result<Option<Self>, RenderError> {
        let body = label.labels.text_properties;
        let mut look = chart.body_look(body)?;
        look.face = Some(chart.body_face(body));
        let look = measured(&look);
        let measure = |line: &str| chart.measure(&look, line);
        // A label wraps where its line would pass a fifth of the chart's width less 5 px:
        // PowerPoint 16.113 for Mac broke "Sales / Alpha / 30" and "Delta; 36; 29%" in a
        // 400 px frame (80 px) and kept "Sales / Beta /" (74.5 px) whole
        // (`chart-text.pptx` slide 12).
        let limit = LABEL_WRAP_SHARE * chart_size.0 - LABEL_WRAP_MARGIN;
        let lines: Vec<String> = text
            .split('\n')
            .flat_map(|raw| wrap_label_line(raw, limit, &measure))
            .collect();
        let text = ChartText {
            lines: lines
                .iter()
                .map(|line| vec![look.run(line.as_str())])
                .collect(),
        };
        if !chart.env.takes_words(&text) {
            return Ok(None);
        }
        let text_width = lines.iter().map(|line| measure(line)).fold(0.0, f64::max);
        let key = (label.labels.show_legend_key == Some(true))
            .then(|| LabelKey::of(look.size_pt, key_color));
        let geom = LabelGeom::new(
            key.map_or(text_width, |k| k.box_width(text_width)),
            pt_px(look.size_pt),
            (look.face.as_deref(), look.ea_face.as_deref()),
            body.and_then(stated_turn).unwrap_or(0.0),
            chart.measurer(),
        )
        .with_lines(lines.len());
        let mut at = place(&host, label.labels.position, &geom);
        let stated = (at.x, at.y);
        let placed = resolve_layout(
            label.layout.as_ref(),
            chart_size.0,
            chart_size.1,
            Rect {
                x: at.x,
                y: at.y,
                w: 0.0,
                h: 0.0,
            },
        );
        let moved = (placed.x - at.x).abs() > 0.5 || (placed.y - at.y).abs() > 0.5;
        // A label stays inside the chart's frame: PowerPoint 16.113 for Mac kept the box of a
        // label dragged past the bottom 1.5 px from it (`chart-text.pptx` slide 13).
        let (box_w, box_h) = geom.extent();
        let keep = |centre: f64, half: f64, frame: f64| {
            let (lo, hi) = (LABEL_FRAME_MARGIN + half, frame - LABEL_FRAME_MARGIN - half);
            if lo <= hi {
                centre.clamp(lo, hi)
            } else {
                centre
            }
        };
        let middle = (
            keep(at.centre.0 + placed.x - at.x, box_w / 2.0, chart_size.0),
            keep(at.centre.1 + placed.y - at.y, box_h / 2.0, chart_size.1),
        );
        stand(&mut at, middle);
        Ok(Some(Self {
            label,
            host,
            text,
            text_width,
            key,
            geom,
            stated,
            at,
            moved,
            line: None,
        }))
    }

    /// The box the label takes among the labels of a pie.
    pub(crate) fn slice_box(&self) -> LabelBox {
        LabelBox {
            middle: (self.at.centre.0, self.at.centre.1 - LINES_DROP),
            half: self.geom.half_box(),
        }
    }

    /// What the label stands against where it found no place inside its slice and nothing moved it.
    pub(crate) fn outside(&self) -> Option<Outside> {
        if self.moved {
            return None;
        }
        self.host.outside(self.label.labels.position, &self.geom)
    }

    /// Takes the box of the label to `middle`, at the end of the leader line `line`.
    pub(crate) fn take(&mut self, middle: (f64, f64), line: LeaderWay) {
        stand(&mut self.at, (middle.0, middle.1 + LINES_DROP));
        self.line = Some(line);
    }

    /// The leader line back to the point, where the label was taken from it and `c:showLeaderLines` is
    /// on: a slice's in two strokes, a straight one for any other mark.
    fn leader_line(&self, chart: &Chart<'_, '_>) -> Result<Vec<Item>, RenderError> {
        if !(self.moved || self.line.is_some())
            || !self.label.labels.show_leader_lines.unwrap_or(false)
        {
            return Ok(Vec::new());
        }
        let leader = self.label.labels.leader_lines.as_ref();
        let slice = self.host.slice_leader();
        let (colour, width) = if slice.is_some() {
            (LEADER_LINE, LEADER_LINE_PX)
        } else {
            (OTHER_LEADER_LINE, OTHER_LEADER_LINE_PX)
        };
        let stated = chart.env.drawn_outline(leader.and_then(|l| l.line))?;
        let line = line_or(stated.as_ref(), ResolvedColor::opaque(colour), width);
        let path = match (self.line, slice) {
            (Some(way), _) => strokes(way)?,
            (None, Some(slice)) => strokes(self.way_from(&slice))?,
            (None, None) => segment(self.stated.0, self.stated.1, self.at.x, self.at.y)?,
        };
        Ok(chart
            .env
            .path_item(path, None, line.as_ref())?
            .into_iter()
            .collect())
    }

    /// The way of a slice's leader line to the near edge of a label that a layout moved: out from the
    /// slice to a point [`LEADER_TAIL`] short of the label, then level into it (`chart-text.pptx` slide
    /// 13).
    fn way_from(&self, SliceLeader { from, gap, drop }: &SliceLeader) -> LeaderWay {
        let centre = self.at.centre;
        let side = if centre.0 > from.0 { 1.0 } else { -1.0 };
        let edge = centre.0 - side * (self.geom.width / 2.0 + gap);
        let level = centre.1 + drop;
        [*from, (edge - side * LEADER_TAIL, level), (edge, level)]
    }

    /// The label's fill and border, where it states either.
    fn boxed(&self, chart: &Chart<'_, '_>) -> Result<Option<Item>, RenderError> {
        let look = &self.label.labels.look;
        if look.fill.is_none() && look.line.is_none() {
            return Ok(None);
        }
        // The box of a label with a fill or an outline is its text's line box grown 4 px
        // each side and 2.65 over and 1.35 under, turned with the text.
        let (geom, centre) = (&self.geom, self.at.centre);
        let rows = self.text.lines.len() as f64;
        let rect = Rect {
            x: centre.0 - (geom.width + 2.0 * LABEL_BOX_PAD_X) / 2.0,
            y: centre.1 - geom.pitch() * rows / 2.0 - LABEL_BOX_PAD_TOP,
            w: geom.width + 2.0 * LABEL_BOX_PAD_X,
            h: geom.pitch() * rows + LABEL_BOX_PAD_TOP + LABEL_BOX_PAD_BOTTOM,
        };
        let (fill, outline) = chart.env.look(look)?;
        Ok(chart
            .env
            .stated_rect(fill.as_ref(), outline.as_ref(), rect, 0.0)?
            .map(|boxed| match self.turn() {
                Some(turn) => turned(vec![boxed], turn),
                None => boxed,
            }))
    }

    /// The turn of the label's text, degrees, and the point it turns about.
    fn turn(&self) -> Option<(f64, f64, f64)> {
        let centre = self.at.centre;
        (self.geom.turn.abs() > f64::EPSILON).then_some((self.geom.turn, centre.0, centre.1))
    }

    /// What the label draws: its leader line, its box, its key and its lines.
    pub(crate) fn draw(self, chart: &Chart<'_, '_>) -> Result<Vec<Item>, RenderError> {
        let mut out = self.leader_line(chart)?;
        out.extend(self.boxed(chart)?);
        let (at, turn) = (&self.at, self.turn());
        // Lines of a label sit centred on its box: a left or right anchored label's lines
        // centre on the middle of its widest line.
        let (anchor, x) = if let Some(key) = &self.key {
            let left = LabelKey::box_left(at.anchor, at.x, self.geom.width);
            let words: Vec<Item> = key.draw(chart, left, at.centre.1)?.into_iter().collect();
            match turn.filter(|_| !words.is_empty()) {
                Some(turn) => out.push(turned(words, turn)),
                None => out.extend(words),
            }
            let text_left = key.text_left(left);
            if self.text.lines.len() > 1 {
                (Anchor::Middle, text_left + self.text_width / 2.0)
            } else {
                (Anchor::Start, text_left)
            }
        } else if self.text.lines.len() > 1 {
            let middle = match at.anchor {
                Anchor::Start => at.x + self.geom.width / 2.0,
                Anchor::End => at.x - self.geom.width / 2.0,
                Anchor::Middle => at.x,
            };
            (Anchor::Middle, middle)
        } else {
            (at.anchor, at.x)
        };
        let (top, pitch) = (at.y, self.geom.pitch());
        for (i, line) in self.text.lines.into_iter().enumerate() {
            if line.iter().all(|run| run.run.text.is_empty()) {
                continue;
            }
            let text = ChartText { lines: vec![line] };
            let baseline = top + i as f64 * pitch;
            out.extend(chart.env.taken_text(&text, (x, baseline), anchor, turn)?);
        }
        Ok(out)
    }
}

/// `at` moved so that the middle of its box stands at `middle`.
fn stand(at: &mut Placed, middle: (f64, f64)) {
    at.x += middle.0 - at.centre.0;
    at.y += middle.1 - at.centre.1;
    at.centre = middle;
}

/// `items` turned by an angle in degrees about a point.
fn turned(items: Vec<Item>, (angle, x, y): (f64, f64, f64)) -> Item {
    let mut group = Group::new(items);
    group.transform = Affine::rotate(angle, x, y);
    Item::Group(group)
}

/// The two strokes of a slice's leader line.
fn strokes([from, elbow, end]: LeaderWay) -> Result<Path, RenderError> {
    Ok(PathBuilder::new()
        .move_to(from.0, from.1)
        .line_to(elbow.0, elbow.1)
        .line_to(end.0, end.1)
        .finish()?)
}

/// One point's label at `host`, where its `c:dLblPos` and its `c:layout` put it, with its leader line.
pub(crate) fn point_label(
    chart: &Chart<'_, '_>,
    label: PointLabel<'_>,
    text: &str,
    mark: (Host, ResolvedColor),
    chart_size: (f64, f64),
) -> Result<Vec<Item>, RenderError> {
    match LaidLabel::of(chart, label, text, mark, chart_size)? {
        Some(laid) => laid.draw(chart),
        None => Ok(Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::wrap_label_line;
    use crate::chart::common::breaks::tests::{texts, width};

    /// The lines of a label whose words are added to a line one after another, each space in a row
    /// ending a word of its own.
    fn added(line: &str, limit: f64) -> Vec<String> {
        let mut out = Vec::new();
        let mut current = String::new();
        for word in line.split(' ') {
            let longer = format!("{current} {word}");
            if current.is_empty() {
                word.clone_into(&mut current);
            } else if width(&longer) <= limit {
                current = longer;
            } else {
                out.push(std::mem::replace(&mut current, word.to_owned()));
            }
        }
        out.push(current);
        out
    }

    #[test]
    fn a_label_breaks_where_it_does_when_its_words_are_added_one_by_one() {
        let stated = [
            "",
            " ",
            "   ",
            "a",
            " a",
            "a ",
            "WW  ",
            "Sales Alpha 30",
            "a  b",
        ];
        let stated = stated.map(str::to_owned).into_iter();
        for line in stated.chain(texts(400, "iW ab  ")) {
            for limit in [0.0, 9.0, 18.0, 20.0, 31.25, 55.0, 90.0, 400.0] {
                let lines = wrap_label_line(&line, limit, &width);
                assert_eq!(lines, added(&line, limit), "{line:?} in {limit}");
            }
        }
    }
}

//! The caches a series and a title draw from: numbers, strings and category levels in
//! point order.
//!
//! PowerPoint draws a chart from its caches, never from the workbook. A point stands where its
//! `@idx` puts it: a cache holds no point for a blank cell, and PowerPoint 16.114 left that
//! category of a column and a line chart empty (`testing/powerpoint-probes/chart-blank-cells`).

use crate::chart::series::{
    CategoryNumbers, CellFormats, ChartCategoryLabel, MAX_CATEGORY_LEVELS, PointName,
};
use crate::schema::{a, c};

use super::tokens::cell_format;

/// The most points past those a cache holds that its `c:ptCount` or a point's `@idx` counts,
/// so a number far past them cannot make the chart lay out millions of empty slots.
pub const MAX_BLANKS: usize = 32_000;

/// The cached text of a cell that holds the error `#N/A`. Excel caches 0 for every other
/// error (`testing/powerpoint-probes/chart-workbook-errors`).
const NOT_AVAILABLE: &str = "#N/A";

/// The points of `pts` that have an entry in [`by_index`], each with that entry's place.
fn entries<P>(pts: &[P], idx: impl Fn(&P) -> Option<i64>) -> impl Iterator<Item = (usize, &P)> {
    let most = pts.len().saturating_add(MAX_BLANKS);
    pts.iter().enumerate().filter_map(move |(place, pt)| {
        let at = idx(pt).map_or(Some(place), |i| usize::try_from(i).ok())?;
        (at < most).then_some((at, pt))
    })
}

/// How many entries [`by_index`] gives: up to the last point that has one, or up to `counted`
/// where that is further.
fn length<P>(pts: &[P], idx: impl Fn(&P) -> Option<i64>, counted: usize) -> usize {
    let last = entries(pts, idx).map(|(at, _)| at + 1).max().unwrap_or(0);
    last.max(counted.min(pts.len().saturating_add(MAX_BLANKS)))
}

/// The points of a cache by their `@idx`: entry `i` the point naming it, `None` where the
/// cache holds none. A point naming no index stands at its place in the list. The entries end
/// with the last point held, or where `counted` ends them.
fn by_index<P>(
    pts: &[P],
    idx: impl Fn(&P) -> Option<i64> + Copy,
    counted: usize,
) -> Vec<Option<&P>> {
    let mut out: Vec<Option<&P>> = vec![None; length(pts, idx, counted)];
    for (at, pt) in entries(pts, idx) {
        out[at] = Some(pt);
    }
    out
}

/// How many points [`numbers`] gives, the blanks among them.
pub(super) fn number_places(data: Option<&c::NumData>) -> usize {
    let counted = point_count(data).unwrap_or(0);
    data.map_or(0, |d| length(&d.pt, |pt| pt.idx, counted))
}

/// How many labels [`strings`] gives, the empty ones among them.
pub(super) fn string_places(pts: &[c::StrVal]) -> usize {
    length(pts, |pt| pt.idx, 0)
}

/// The points of a numeric cache by their index, as many as its `c:ptCount` counts at least.
fn number_points(data: Option<&c::NumData>) -> Vec<Option<&c::NumVal>> {
    let counted = point_count(data).unwrap_or(0);
    data.map_or_else(Vec::new, |d| by_index(&d.pt, |pt| pt.idx, counted))
}

/// Whether a cached point is the one of a cell holding `#N/A`.
fn is_not_available(pt: &c::NumVal) -> bool {
    pt.v.as_deref().is_some_and(|v| v.trim() == NOT_AVAILABLE)
}

/// The numbers of a numeric cache by point: `NaN` for a blank, which is a point the cache does
/// not hold and one of a cell holding `#N/A` ([`not_available`] tells the two apart), and 0
/// for a text naming no finite number.
pub(super) fn numbers(data: Option<&c::NumData>) -> Vec<f64> {
    number_points(data)
        .into_iter()
        .map(|pt| match pt {
            Some(pt) if !is_not_available(pt) => {
                pt.v.as_deref()
                    .and_then(|v| v.trim().parse::<f64>().ok())
                    .filter(|v| v.is_finite())
                    .unwrap_or(0.0)
            }
            _ => f64::NAN,
        })
        .collect()
}

/// The points of a numeric cache whose cells hold `#N/A`, in point order.
pub(super) fn not_available(data: Option<&c::NumData>) -> Vec<usize> {
    number_points(data)
        .into_iter()
        .enumerate()
        .filter(|(_, pt)| pt.is_some_and(is_not_available))
        .map(|(i, _)| i)
        .collect()
}

/// The numeric cache of a value source: its reference's cache or its literal.
pub(super) fn num_data(source: Option<&c::NumDataSource>) -> Option<&c::NumData> {
    match source?.choice.as_ref()? {
        c::NumDataSourceChoiceChoice::NumRef(r) => r.num_cache.as_deref(),
        c::NumDataSourceChoiceChoice::NumLit(l) => Some(l),
    }
}

/// The numeric cache of an axis source, where it holds numbers.
pub(super) fn axis_num_data(source: Option<&c::AxDataSource>) -> Option<&c::NumData> {
    match source?.choice.as_ref()? {
        c::AxDataSourceChoiceChoice::NumRef(r) => r.num_cache.as_deref(),
        c::AxDataSourceChoiceChoice::NumLit(l) => Some(l),
        _ => None,
    }
}

/// The number formats of the cells of a numeric cache, by point as [`numbers`] gives them.
pub(super) fn cell_formats(data: Option<&c::NumData>) -> CellFormats {
    let stated = data.is_some_and(|data| data.pt.iter().any(|pt| pt.format_code.is_some()));
    let own = |pt: Option<&c::NumVal>| cell_format(pt?.format_code.as_deref());
    CellFormats {
        shared: data.and_then(|data| cell_format(data.format_code.as_deref())),
        own: if stated {
            number_points(data).into_iter().map(own).collect()
        } else {
            Vec::new()
        },
    }
}

/// The number of points a numeric cache's `c:ptCount` counts, where it states one.
pub(super) fn point_count(data: Option<&c::NumData>) -> Option<usize> {
    data?
        .pt_count
        .as_deref()?
        .val
        .and_then(|n| usize::try_from(n).ok())
}

/// The most characters of a name a chart draws, thirty times the longest in the corpus: a
/// series' name stands in the label of each of its points and in the legend.
pub(super) const NAME_CHARACTERS: usize = 1 << 10;

/// `text` up to [`NAME_CHARACTERS`].
pub(crate) fn held(text: Option<&str>) -> Option<String> {
    let text = text?;
    let end = text.char_indices().nth(NAME_CHARACTERS);
    Some(text[..end.map_or(text.len(), |(end, _)| end)].to_owned())
}

/// The texts of a string cache by point, an empty one for a point it does not hold. Its
/// `c:ptCount` adds none: PowerPoint 16.114 drew no more categories for one above its points
/// (`testing/powerpoint-probes/unprobed-rows`).
fn strings(pts: &[c::StrVal]) -> Vec<String> {
    by_index(pts, |pt| pt.idx, 0)
        .into_iter()
        .map(|pt| pt.and_then(|pt| held(pt.v.as_deref())).unwrap_or_default())
        .collect()
}

/// The categories of a chart as the cache they are read from gives them.
#[derive(Default)]
pub(super) struct Categories {
    pub labels: Vec<String>,
    /// The outer levels of a multi-level cache.
    pub levels: Vec<Vec<ChartCategoryLabel>>,
    /// The point count a multi-level cache states (`c:ptCount`).
    pub count: Option<u32>,
    /// The cells of a numeric cache, one for each label.
    pub numbers: Option<CategoryNumbers>,
}

impl Categories {
    /// Those of a string cache.
    fn of_strings(pts: &[c::StrVal]) -> Self {
        Self {
            labels: strings(pts),
            ..Self::default()
        }
    }

    /// Those of a numeric cache, its cached texts the labels as [`strings`] reads a string cache's.
    fn of_numbers(data: &c::NumData) -> Self {
        let points = by_index(&data.pt, |pt| pt.idx, 0);
        let label = |pt: &Option<&c::NumVal>| pt.and_then(|pt| held(pt.v.as_deref()));
        let format = data.format_code.as_deref();
        Self {
            labels: points
                .iter()
                .map(|pt| label(pt).unwrap_or_default())
                .collect(),
            numbers: Some(CategoryNumbers {
                format: cell_format(format),
                names: points
                    .into_iter()
                    .map(|pt| number_name(pt, format))
                    .collect(),
            }),
            ..Self::default()
        }
    }

    /// Holds `count` categories where it holds any: the ones past them fall away, and the ones it lacks have no
    /// name.
    pub(super) fn hold(&mut self, count: usize) {
        if self.labels.is_empty() {
            return;
        }
        self.labels.resize(count, String::new());
        if let Some(numbers) = &mut self.numbers {
            numbers.names.resize(count, PointName::Text(String::new()));
        }
    }
}

/// The category labels and outer levels of the first source in `sources` holding a
/// cache: a string or numeric cache gives its points' text; a multi-level cache gives its
/// innermost level as the labels (it is cached first, `c:lvl` in `CT_MultiLvlStrData`)
/// and each later level, at most [`MAX_CATEGORY_LEVELS`], as labels at the first point of
/// the group they name, with the point count the multi-level cache states (`c:ptCount`).
pub(super) fn categories<'s>(
    sources: impl IntoIterator<Item = Option<&'s c::AxDataSource>>,
) -> Categories {
    for source in sources {
        let Some(choice) = source.and_then(|s| s.choice.as_ref()) else {
            continue;
        };
        use c::AxDataSourceChoiceChoice as A;
        match choice {
            A::StrRef(r) => {
                if let Some(cache) = r.str_cache.as_deref() {
                    return Categories::of_strings(&cache.pt);
                }
            }
            A::NumRef(r) => {
                if let Some(cache) = r.num_cache.as_deref() {
                    return Categories::of_numbers(cache);
                }
            }
            A::StrLit(l) => return Categories::of_strings(&l.pt),
            A::NumLit(l) => return Categories::of_numbers(l),
            A::MultiLvlStrRef(r) => {
                let Some(cache) = r.multi_lvl_str_cache.as_deref() else {
                    continue;
                };
                let Some(first) = cache.lvl.first() else {
                    continue;
                };
                let outer = cache.lvl[1..]
                    .iter()
                    .take(MAX_CATEGORY_LEVELS)
                    .map(|lvl| outer_level(&lvl.pt))
                    .filter(|labels| !labels.is_empty())
                    .collect();
                let count = cache
                    .pt_count
                    .as_deref()
                    .and_then(|c| c.val)
                    .and_then(|n| u32::try_from(n).ok());
                return Categories {
                    levels: outer,
                    count,
                    ..Categories::of_strings(&first.pt)
                };
            }
        }
    }
    Categories::default()
}

/// The names of `count` points: those the first of `sources` that holds any gives, an empty text
/// for a point past them, and the points' own numbers from 1 where none holds one.
pub(crate) fn point_names<'s>(
    sources: impl IntoIterator<Item = Option<&'s c::AxDataSource>>,
    count: usize,
) -> Vec<PointName> {
    for source in sources {
        let mut names: Vec<PointName> = if let Some(data) = axis_num_data(source) {
            let format = data.format_code.as_deref();
            let points = number_points(Some(data)).into_iter().take(count);
            points.map(|pt| number_name(pt, format)).collect()
        } else {
            let mut texts = categories([source]);
            texts.labels.truncate(count);
            let texts = under(texts.labels, &texts.levels).into_iter();
            texts.map(PointName::Text).collect()
        };
        if !names.is_empty() {
            names.resize(count, PointName::Text(String::new()));
            return names;
        }
    }
    let number = |place| PointName::Number {
        value: place as f64,
        format: None,
    };
    (1..=count).map(number).collect()
}

/// The most characters the names over its categories add to the names of a chart's points together,
/// each of them standing in the name of every point of its group.
const OVER_CHARACTERS: usize = 1 << 20;

/// `names`, each after the names `levels` give the groups it stands in, the outermost first and a
/// blank between two; of `levels` the nearest comes first.
///
/// PowerPoint 16.114 for Mac named the points of a column and of a pie chart whose categories stand
/// in groups 2024 and 2025 "2024 Q1", "2024 Q2", "2025 Q3" and "2025 Q4"
/// (`testing/powerpoint-probes/side-legend`).
pub(crate) fn under(mut names: Vec<String>, levels: &[Vec<ChartCategoryLabel>]) -> Vec<String> {
    let mut left = OVER_CHARACTERS;
    for level in levels {
        let mut groups = level.iter().peekable();
        let (mut over, mut length) = ("", 0);
        for (point, name) in (0..).zip(&mut names) {
            while let Some(group) = groups.next_if(|group| group.idx <= point) {
                over = &group.label;
                length = over.chars().count() + 1;
            }
            if over.is_empty() {
                continue;
            }
            let Some(rest) = left.checked_sub(length) else {
                return names;
            };
            left = rest;
            *name = held(Some(&format!("{over} {name}"))).unwrap_or_default();
        }
    }
    names
}

/// The name the cell of `point` gives, shown in `format` where the point states none of its own.
fn number_name(point: Option<&c::NumVal>, format: Option<&str>) -> PointName {
    let text = point
        .and_then(|pt| held(pt.v.as_deref()))
        .unwrap_or_default();
    match text.trim().parse::<f64>() {
        Ok(value) if value.is_finite() => PointName::Number {
            value,
            format: cell_format(point.and_then(|pt| pt.format_code.as_deref()).or(format)),
        },
        _ => PointName::Text(text),
    }
}

/// One outer level's labels in point order; a point stating no index is left out.
fn outer_level(pts: &[c::StrVal]) -> Vec<ChartCategoryLabel> {
    let mut labels: Vec<ChartCategoryLabel> = pts
        .iter()
        .filter_map(|pt| {
            let idx = u32::try_from(pt.idx?).ok()?;
            Some(ChartCategoryLabel {
                idx,
                label: held(pt.v.as_deref()).unwrap_or_default(),
            })
        })
        .collect();
    labels.sort_by_key(|l| l.idx);
    labels
}

/// A series' name: the first cached point of its cell reference, else its literal value.
pub(super) fn series_name(tx: &c::SerTx) -> Option<String> {
    match tx.choice.as_ref()? {
        c::SerTxChoiceChoice::StrRef(r) => held(r.str_cache.as_deref()?.pt.first()?.v.as_deref()),
        c::SerTxChoiceChoice::V(v) => held(Some(v)),
    }
}

/// The texts of a string cache by point: entry `i` the text of `c:pt idx="i"`; a point
/// the cache leaves out, or one with a negative index, has none. The list is no longer than
/// `points`, the series' point count, so a cache naming a far index allocates nothing for it.
pub(super) fn texts_by_point(data: Option<&c::StrData>, points: usize) -> Vec<Option<String>> {
    let mut out: Vec<Option<String>> = Vec::new();
    for pt in data.map_or(&[][..], |d| d.pt.as_slice()) {
        let Some(i) = pt
            .idx
            .and_then(|i| usize::try_from(i).ok())
            .filter(|&i| i < points)
        else {
            continue;
        };
        if out.len() <= i {
            out.resize(i + 1, None);
        }
        out[i] = held(pt.v.as_deref());
    }
    out
}

/// The text of a title's or label's `c:tx`: its rich body's runs and fields joined, or
/// the first cached point of its cell reference or literal; `None` for an empty body.
pub(super) fn plain_text(tx: &c::Tx) -> Option<String> {
    match tx.choice.as_ref()? {
        c::TxChoiceChoice::Rich(body) => {
            let text = body_text(body);
            (!text.is_empty()).then_some(text)
        }
        c::TxChoiceChoice::StrRef(r) => r.str_cache.as_deref()?.pt.first()?.v.clone(),
        c::TxChoiceChoice::StrLit(l) => l.pt.first()?.v.clone(),
    }
}

/// Every run's and field's text of `body`, joined.
fn body_text(body: &a::TextBody) -> String {
    let mut out = String::new();
    for p in &body.p {
        for run in &p.choice {
            match run {
                a::TextParagraphChoiceChoice::R(r) => out.push_str(r.t.as_deref().unwrap_or("")),
                a::TextParagraphChoiceChoice::Fld(f) => {
                    out.push_str(f.t.as_deref().unwrap_or(""));
                }
                _ => {}
            }
        }
    }
    out
}

/// The rich body of a `c:tx`.
pub(super) fn rich(tx: Option<&c::Tx>) -> Option<&a::TextBody> {
    match tx?.choice.as_ref()? {
        c::TxChoiceChoice::Rich(body) => Some(body),
        _ => None,
    }
}

#[cfg(test)]
mod tests;

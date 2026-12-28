//! What a series reads from the part's `cx:data` caches.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::chart::{cell_format, held};
use crate::schema::cx;

/// The most points one series reads from its caches. A deck states a level's `ptCount` as
/// a number of its choosing, and a hundred thousand samples is already past what a
/// histogram or a box plot tells apart, so a longer level is read as far as this and its
/// tail is not drawn.
pub const MAX_POINTS: usize = 100_000;

/// The most category levels one series reads. Office builds a hierarchy from a handful of
/// spreadsheet columns; a deeper one keeps its first levels as the part states them (the
/// leaf level first), which bounds the depth every walk of the hierarchy recurses to.
pub const MAX_LEVELS: usize = 16;

/// The most entries of every level and value list one chart reads together, ten times the points of
/// a series: a level holds as many as its `ptCount` says, whatever points it states.
const MAX_ENTRIES: usize = 1 << 20;

/// The points one series reads: its category levels (leaf level first, as the part states
/// them) and its values, both by point index.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SeriesPoints {
    /// Each category level, leaf first; a point a level does not name is empty.
    pub levels: Vec<Vec<String>>,
    /// Each point's value; a point the cache does not give, or gives as no finite number,
    /// is `None`.
    pub values: Vec<Option<f64>>,
    /// The value level's `@formatCode`.
    pub format_code: Option<String>,
}

impl SeriesPoints {
    /// How many points the series has.
    #[must_use]
    pub fn len(&self) -> usize {
        self.values.len()
    }

    /// Whether the series has no point.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// The leaf category of point `i`; empty where none is named.
    #[must_use]
    pub fn category(&self, i: usize) -> &str {
        self.levels
            .first()
            .and_then(|level| level.get(i))
            .map_or("", String::as_str)
    }

    /// The value of point `i`.
    #[must_use]
    pub fn value(&self, i: usize) -> Option<f64> {
        self.values.get(i).copied().flatten()
    }
}

/// A level's point count, at most [`MAX_POINTS`]; a count that is not a non-negative
/// number reads as 0.
fn count(pt_count: Option<i64>) -> usize {
    pt_count
        .and_then(|n| usize::try_from(n).ok())
        .unwrap_or(0)
        .min(MAX_POINTS)
}

/// A point's index, where it is one inside a level of `len` points.
fn slot(idx: Option<i64>, len: usize) -> Option<usize> {
    idx.and_then(|i| usize::try_from(i).ok())
        .filter(|i| *i < len)
}

/// The points each `cx:data` of a chart gives, read once however many series read it.
pub(super) struct Data<'a> {
    /// Each `cx:data` by its id: the first written, where several state it.
    by_id: BTreeMap<i64, &'a cx::Data>,
    read: BTreeMap<i64, Arc<SeriesPoints>>,
    /// The entries that may still be read.
    left: usize,
}

impl<'a> Data<'a> {
    pub(super) fn of(data: &'a [cx::Data]) -> Self {
        let mut by_id = BTreeMap::new();
        for data in data {
            if let Some(id) = data.id {
                by_id.entry(id).or_insert(data);
            }
        }
        Self {
            by_id,
            read: BTreeMap::new(),
            left: MAX_ENTRIES,
        }
    }

    /// The points of a series naming the data `id`.
    pub(super) fn points(&mut self, id: Option<i64>) -> Arc<SeriesPoints> {
        let Some((id, data)) = id.and_then(|id| Some((id, *self.by_id.get(&id)?))) else {
            return Arc::default();
        };
        let left = &mut self.left;
        let points = self
            .read
            .entry(id)
            .or_insert_with(|| Arc::new(series_points(data, left)));
        Arc::clone(points)
    }
}

/// How many entries and points the data of `space` state.
pub(super) fn stated_entries(data: &[cx::Data]) -> usize {
    let dimensions = data.iter().flat_map(|data| &data.choice);
    dimensions
        .map(|dimension| match dimension {
            cx::DataChoiceChoice::NumDim(dim) => dim
                .lvl
                .first()
                .map_or(0, |level| count(level.pt_count) + level.pt.len()),
            cx::DataChoiceChoice::StrDim(dim) => {
                let levels = dim.lvl.iter().take(MAX_LEVELS);
                levels.map(|l| count(l.pt_count) + l.pt.len()).sum()
            }
        })
        .fold(0, usize::saturating_add)
}

/// `len` entries, or as many as are `left`, taken from them.
fn within(len: usize, left: &mut usize) -> usize {
    let len = len.min(*left);
    *left -= len;
    len
}

/// The points the series reading `data` holds: the value dimension is the `val` one, else
/// `size`, read from its first level; the categories are the first `cat` string dimension's
/// levels. An `x`, `y` or `colorVal` dimension holds no values: PowerPoint 16.114 drew an
/// aggregated column series whose numbers were an `x` or a `y` dimension as one count to
/// each category, so a series with categories and no value dimension reads 1 for each
/// point (`testing/powerpoint-probes/chartex-drawing`, `dims`).
fn series_points(data: &cx::Data, left: &mut usize) -> SeriesPoints {
    let mut numeric: Option<(u8, &cx::NumericLevel)> = None;
    let mut levels: Option<Vec<Vec<String>>> = None;
    for dimension in &data.choice {
        match dimension {
            cx::DataChoiceChoice::NumDim(dim) => {
                let rank = match dim.type_ {
                    Some(cx::NumericDimensionType::Val) => 0,
                    Some(cx::NumericDimensionType::Size) => 1,
                    Some(
                        cx::NumericDimensionType::X
                        | cx::NumericDimensionType::Y
                        | cx::NumericDimensionType::ColorVal,
                    ) => continue,
                    _ => 2,
                };
                if numeric.is_none_or(|(best, _)| rank < best)
                    && let Some(level) = dim.lvl.first()
                {
                    numeric = Some((rank, level));
                }
            }
            cx::DataChoiceChoice::StrDim(dim)
                if levels.is_none() && dim.type_ == Some(cx::StringDimensionType::Cat) =>
            {
                let read = dim.lvl.iter().take(MAX_LEVELS);
                levels = Some(read.map(|level| string_level(level, left)).collect());
            }
            cx::DataChoiceChoice::StrDim(_) => {}
        }
    }
    let levels = levels.unwrap_or_default();
    let mut values = Vec::new();
    let mut format_code = None;
    if let Some((_, level)) = numeric {
        let len = within(count(level.pt_count), left);
        values = vec![None; len];
        for pt in &level.pt {
            if let Some(i) = slot(pt.idx, len) {
                values[i] = pt
                    .text
                    .as_deref()
                    .and_then(|t| t.trim().parse::<f64>().ok())
                    .filter(|v| v.is_finite());
            }
        }
        format_code = cell_format(level.format_code.as_deref());
    }
    let longest = levels.iter().map(Vec::len).max().unwrap_or(0);
    if numeric.is_none() {
        values = vec![Some(1.0); longest];
    } else if values.len() < longest {
        values.resize(longest, None);
    }
    SeriesPoints {
        levels,
        values,
        format_code,
    }
}

/// A string level's texts by point index.
fn string_level(level: &cx::StringLevel, left: &mut usize) -> Vec<String> {
    let len = within(count(level.pt_count), left);
    let mut texts = vec![String::new(); len];
    for pt in &level.pt {
        if let Some(i) = slot(pt.idx, len) {
            texts[i] = held(pt.text.as_deref()).unwrap_or_default();
        }
    }
    texts
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use typecore_ooxml::read_fragment;

    use super::{Data, MAX_ENTRIES, MAX_POINTS, stated_entries};
    use crate::schema::cx;

    const NS: &str = r#"xmlns:cx="http://schemas.microsoft.com/office/drawing/2014/chartex""#;

    /// `count` data of `levels` category levels, each stating the most points and holding one.
    fn data(count: usize, levels: usize) -> Vec<cx::Data> {
        let level = format!(r#"<cx:lvl ptCount="{MAX_POINTS}"><cx:pt idx="0">a</cx:pt></cx:lvl>"#);
        let dim = format!(
            r#"<cx:strDim type="cat">{}</cx:strDim>"#,
            level.repeat(levels)
        );
        let read = |id: usize| {
            let xml = format!(r#"<cx:data {NS} id="{id}">{dim}</cx:data>"#);
            read_fragment(xml.as_bytes()).expect("data")
        };
        (0..count).map(read).collect()
    }

    #[test]
    fn series_of_the_same_data_share_its_points() {
        let data = data(1, 2);
        let mut read = Data::of(&data);
        let first = read.points(Some(0));
        assert_eq!((first.levels.len(), first.len()), (2, MAX_POINTS));
        assert_eq!(first.category(0), "a");
        assert!((0..1_000).all(|_| Arc::ptr_eq(&read.points(Some(0)), &first)));
        assert_eq!(read.left, MAX_ENTRIES - 2 * MAX_POINTS);
        assert!(read.points(Some(7)).is_empty() && read.points(None).is_empty());
    }

    #[test]
    fn the_data_of_a_chart_hold_a_bounded_number_of_entries_together() {
        let data = data(8, 2);
        let mut read = Data::of(&data);
        let held: Vec<usize> = (0..8)
            .map(|id| read.points(Some(id)).levels.iter().map(Vec::len).sum())
            .collect();
        assert_eq!(held.iter().sum::<usize>(), MAX_ENTRIES);
        assert_eq!(held[..5], [2 * MAX_POINTS; 5]);
        assert_eq!(held[6..], [0, 0]);
        assert_eq!(stated_entries(&data), 8 * 2 * (MAX_POINTS + 1));
    }
}

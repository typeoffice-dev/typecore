//! What a series reads from the part's `cx:data` caches.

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

/// The points the series reading `data` holds: the value dimension is the `val` one, else
/// `size`, read from its first level; the categories are the first `cat` string dimension's
/// levels. An `x`, `y` or `colorVal` dimension holds no values: PowerPoint 16.114 drew an
/// aggregated column series whose numbers were an `x` or a `y` dimension as one count to
/// each category, so a series with categories and no value dimension reads 1 for each
/// point (`testing/powerpoint-probes/chartex-drawing`, `dims`).
pub(super) fn series_points(data: Option<&cx::Data>) -> SeriesPoints {
    let Some(data) = data else {
        return SeriesPoints::default();
    };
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
                levels = Some(dim.lvl.iter().take(MAX_LEVELS).map(string_level).collect());
            }
            cx::DataChoiceChoice::StrDim(_) => {}
        }
    }
    let levels = levels.unwrap_or_default();
    let mut values = Vec::new();
    let mut format_code = None;
    if let Some((_, level)) = numeric {
        let len = count(level.pt_count);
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
        format_code.clone_from(&level.format_code);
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
fn string_level(level: &cx::StringLevel) -> Vec<String> {
    let len = count(level.pt_count);
    let mut texts = vec![String::new(); len];
    for pt in &level.pt {
        if let Some(i) = slot(pt.idx, len) {
            texts[i] = pt.text.clone().unwrap_or_default();
        }
    }
    texts
}

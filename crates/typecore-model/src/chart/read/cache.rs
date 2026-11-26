//! The caches a series and a title draw from: numbers, strings and category levels in
//! point order.
//!
//! PowerPoint draws a chart from its caches, never from the workbook. Points are taken in
//! the order of their `@idx`, as SlideGlance 1's reader took them: a cache that skips an
//! index yields one value fewer rather than a gap.

use crate::chart::series::{ChartCategoryLabel, MAX_CATEGORY_LEVELS};
use crate::schema::{a, c};

/// The numbers of a numeric cache, a point whose value does not read as a finite number
/// (`NaN` and `inf` parse but name no point) taken as 0.
pub(super) fn numbers(data: Option<&c::NumData>) -> Vec<f64> {
    let Some(data) = data else {
        return Vec::new();
    };
    let mut pts: Vec<&c::NumVal> = data.pt.iter().collect();
    pts.sort_by_key(|pt| pt.idx.unwrap_or(0));
    pts.iter()
        .map(|pt| {
            pt.v.as_deref()
                .and_then(|v| v.trim().parse::<f64>().ok())
                .filter(|v| v.is_finite())
                .unwrap_or(0.0)
        })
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

/// Each point's own `@formatCode` in a numeric cache, in the order [`numbers`] takes them.
pub(super) fn point_formats(data: Option<&c::NumData>) -> Vec<Option<String>> {
    let Some(data) = data else {
        return Vec::new();
    };
    let mut pts: Vec<&c::NumVal> = data.pt.iter().collect();
    pts.sort_by_key(|pt| pt.idx.unwrap_or(0));
    pts.iter().map(|pt| pt.format_code.clone()).collect()
}

/// The number of points a numeric cache's `c:ptCount` counts, where it states one.
pub(super) fn point_count(data: Option<&c::NumData>) -> Option<usize> {
    data?
        .pt_count
        .as_deref()?
        .val
        .and_then(|n| usize::try_from(n).ok())
}

/// The `c:formatCode` a numeric cache carries.
pub(super) fn format_code(data: Option<&c::NumData>) -> Option<String> {
    data?.format_code.clone()
}

fn strings(pts: &[c::StrVal]) -> Vec<String> {
    let mut sorted: Vec<&c::StrVal> = pts.iter().collect();
    sorted.sort_by_key(|pt| pt.idx.unwrap_or(0));
    sorted
        .iter()
        .map(|pt| pt.v.clone().unwrap_or_default())
        .collect()
}

fn number_strings(data: &c::NumData) -> Vec<String> {
    let mut sorted: Vec<&c::NumVal> = data.pt.iter().collect();
    sorted.sort_by_key(|pt| pt.idx.unwrap_or(0));
    sorted
        .iter()
        .map(|pt| pt.v.clone().unwrap_or_default())
        .collect()
}

/// The category labels and outer levels of the first source in `sources` holding a
/// cache: a string or numeric cache gives its points' text; a multi-level cache gives its
/// innermost level as the labels (it is cached first, `c:lvl` in `CT_MultiLvlStrData`)
/// and each later level, at most [`MAX_CATEGORY_LEVELS`], as labels at the first point of
/// the group they name, with the point count the multi-level cache states (`c:ptCount`).
pub(super) fn categories<'s>(
    sources: impl IntoIterator<Item = Option<&'s c::AxDataSource>>,
) -> (Vec<String>, Vec<Vec<ChartCategoryLabel>>, Option<u32>) {
    for source in sources {
        let Some(choice) = source.and_then(|s| s.choice.as_ref()) else {
            continue;
        };
        use c::AxDataSourceChoiceChoice as A;
        match choice {
            A::StrRef(r) => {
                if let Some(cache) = r.str_cache.as_deref() {
                    return (strings(&cache.pt), Vec::new(), None);
                }
            }
            A::NumRef(r) => {
                if let Some(cache) = r.num_cache.as_deref() {
                    return (number_strings(cache), Vec::new(), None);
                }
            }
            A::StrLit(l) => return (strings(&l.pt), Vec::new(), None),
            A::NumLit(l) => return (number_strings(l), Vec::new(), None),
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
                return (strings(&first.pt), outer, count);
            }
        }
    }
    (Vec::new(), Vec::new(), None)
}

/// One outer level's labels in point order; a point stating no index is left out.
fn outer_level(pts: &[c::StrVal]) -> Vec<ChartCategoryLabel> {
    let mut labels: Vec<ChartCategoryLabel> = pts
        .iter()
        .filter_map(|pt| {
            let idx = u32::try_from(pt.idx?).ok()?;
            Some(ChartCategoryLabel {
                idx,
                label: pt.v.clone().unwrap_or_default(),
            })
        })
        .collect();
    labels.sort_by_key(|l| l.idx);
    labels
}

/// A series' name: the first cached point of its cell reference, else its literal value.
pub(super) fn series_name(tx: &c::SerTx) -> Option<String> {
    match tx.choice.as_ref()? {
        c::SerTxChoiceChoice::StrRef(r) => r.str_cache.as_deref()?.pt.first()?.v.clone(),
        c::SerTxChoiceChoice::V(v) => Some(v.clone()),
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
        out[i].clone_from(&pt.v);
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

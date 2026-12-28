//! How much a chart part states, counted before any of it is read.

use crate::chart::axis::AxisKind;
use crate::chart::series::{MAX_CATEGORY_LEVELS, MAX_FORECAST_CATEGORIES};
use crate::schema::{a, c};

use super::axis::axes_of;
use super::cache::{axis_num_data, num_data, number_places, rich, string_places};
use super::group::{Series, groups};
use super::tokens::double;

/// What a trendline counts as: the points its curve is sampled at.
const TRENDLINE: usize = 1 << 8;
/// The bytes of a category's name that count as a point.
const NAME_BYTES: usize = 1 << 6;

/// What reading the chart of `space` and drawing it grows with, in points: the points its
/// series' caches give, the blanks among them, and what is stated of single ones, a place for
/// every series and every sub-chart in every category, and the runs of its titles and labels
/// with their characters.
pub fn stated_points(space: &c::ChartSpace) -> u64 {
    let Some(root) = space.chart.as_deref() else {
        return 0;
    };
    let title = root.title.as_deref().map_or(0, title);
    let legend = root.legend.as_deref().map_or(0, |l| l.legend_entry.len());
    let Some(plot) = root.plot_area.as_deref() else {
        return (title + legend) as u64;
    };
    let kinds = [
        AxisKind::Category,
        AxisKind::Value,
        AxisKind::Date,
        AxisKind::Series,
    ];
    let axes: usize = kinds
        .into_iter()
        .flat_map(|kind| axes_of(plot, kind))
        .map(|axis| 1 + axis.title.map_or(0, self::title))
        .sum();
    let groups = groups(plot);
    let labels: usize = groups.iter().filter_map(|g| g.d_lbls).map(labels).sum();
    let series = || groups.iter().flat_map(|g| &g.series);
    let stated: usize = series().map(stated).sum();
    let forecast = series().map(forecast).max().unwrap_or(0);
    let places = series().map(places).max().unwrap_or(0) + forecast;
    let layers = series().count() + groups.len();
    // The product stays far below what 64 bits hold: a part holds fewer than 2^30 bytes.
    (title + legend + axes + labels + stated) as u64 + places as u64 * layers as u64
}

fn stated(series: &Series<'_>) -> usize {
    let numbers = |data: Option<&c::NumDataSource>| number_places(num_data(data));
    let errors = series
        .err_bars
        .iter()
        .map(|bars| 1 + numbers(bars.plus.as_deref()) + numbers(bars.minus.as_deref()));
    let range = series
        .label_range
        .and_then(|range| range.dlbl_range_cache.as_deref())
        .map_or(0, |cache| cache.pt.len());
    1 + categories(series.cat)
        + categories(series.x_val)
        + numbers(series.val)
        + numbers(series.y_val)
        + numbers(series.bubble_size)
        + series.d_pt.len()
        + series.d_lbls.map_or(0, labels)
        + series.trendline.len() * TRENDLINE
        + errors.sum::<usize>()
        + range
}

/// The points of a category source, its outer levels' that are read among them.
fn categories(source: Option<&c::AxDataSource>) -> usize {
    use c::AxDataSourceChoiceChoice as A;
    if let Some(numbers) = axis_num_data(source) {
        return number_places(Some(numbers));
    }
    match source.and_then(|s| s.choice.as_ref()) {
        Some(A::StrRef(r)) => (r.str_cache.as_deref()).map_or(0, |c| names(&c.pt) + blanks(&c.pt)),
        Some(A::StrLit(l)) => names(&l.pt) + blanks(&l.pt),
        Some(A::MultiLvlStrRef(r)) => r.multi_lvl_str_cache.as_deref().map_or(0, |cache| {
            let read = cache.lvl.iter().take(1 + MAX_CATEGORY_LEVELS);
            let blank = cache.lvl.first().map_or(0, |level| blanks(&level.pt));
            blank + read.map(|level| names(&level.pt)).sum::<usize>()
        }),
        Some(A::NumRef(_) | A::NumLit(_)) | None => 0,
    }
}

fn names(points: &[c::StrVal]) -> usize {
    let of = |point: &c::StrVal| 1 + point.v.as_deref().map_or(0, str::len) / NAME_BYTES;
    points.iter().map(of).sum()
}

/// The empty labels between and before the ones `points` hold.
fn blanks(points: &[c::StrVal]) -> usize {
    string_places(points).saturating_sub(points.len())
}

/// The categories `series` makes the axis as wide as.
fn places(series: &Series<'_>) -> usize {
    number_places(num_data(series.val)).max(categories(series.cat))
}

/// The categories the trendlines of `series` add to the axis, whatever length one states.
fn forecast(series: &Series<'_>) -> usize {
    let stated = series
        .trendline
        .iter()
        .filter_map(|line| double(line.forward.as_deref()));
    let longest = stated.fold(0.0, f64::max).ceil();
    longest.min(MAX_FORECAST_CATEGORIES as f64) as usize
}

fn labels(labels: &c::DLbls) -> usize {
    let points = labels.d_lbl.iter();
    1 + points
        .map(|label| 1 + rich(label.tx.as_deref()).map_or(0, stated_runs))
        .sum::<usize>()
}

fn title(title: &c::Title) -> usize {
    rich(title.tx.as_deref()).map_or(0, stated_runs)
}

/// The paragraphs, the runs and the bytes of `body`. A title is broken into lines by measuring
/// what stands on them again and again, so its characters count one by one.
pub(crate) fn stated_runs(body: &a::TextBody) -> usize {
    let runs = body.p.iter().flat_map(|p| &p.choice).map(|run| {
        let text = match run {
            a::TextParagraphChoiceChoice::R(r) => r.t.as_deref(),
            a::TextParagraphChoiceChoice::Fld(f) => f.t.as_deref(),
            a::TextParagraphChoiceChoice::Br(_) | a::TextParagraphChoiceChoice::M(_) => None,
        };
        1 + text.map_or(0, str::len)
    });
    body.p.len() + runs.sum::<usize>()
}

#[cfg(test)]
mod tests {
    use typecore_ooxml::read_fragment;

    use super::{TRENDLINE, stated_points};
    use crate::chart::read::MAX_BLANKS;
    use crate::chart::series::MAX_FORECAST_CATEGORIES;
    use crate::schema::c;

    const NS: &str = r#"xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;

    fn points(title: &str, series: &str) -> u64 {
        let xml = format!(
            "<c:chartSpace {NS}><c:chart>{title}<c:plotArea><c:lineChart>{series}</c:lineChart></c:plotArea></c:chart></c:chartSpace>"
        );
        let space: c::ChartSpace = read_fragment(xml.as_bytes()).expect("a chart space");
        stated_points(&space)
    }

    /// A cache of `points` points stating `count`.
    fn cache(of: &str, count: usize, points: usize) -> String {
        let pts: String = (0..points)
            .map(|i| format!(r#"<c:pt idx="{i}"><c:v>{i}</c:v></c:pt>"#))
            .collect();
        format!(r#"<c:{of}><c:numLit><c:ptCount val="{count}"/>{pts}</c:numLit></c:{of}>"#)
    }

    #[test]
    fn every_series_takes_its_points_and_a_place_in_every_category() {
        let one = |more: &str| {
            format!(
                "<c:ser>{}{}{more}</c:ser>",
                cache("cat", 5, 5),
                cache("val", 5, 5)
            )
        };
        assert_eq!(points("", ""), 0);
        // The series, its categories, its values and a place in each category for it and for
        // the sub-chart it stands in.
        assert_eq!(points("", &one("")), 1 + 5 + 5 + 2 * 5);
        assert_eq!(points("", &one("").repeat(3)), 3 * (1 + 5 + 5) + 4 * 5);
        // Series stating nothing take a place in every category of the one that does.
        let bare = "<c:ser/>".repeat(100);
        assert_eq!(points("", &(one("") + &bare)), (11 + 100) + 102 * 5);
        assert_eq!(
            points(
                "",
                &format!("<c:ser>{}</c:ser>", cache("val", usize::MAX >> 1, 1))
            ),
            1 + 3 * (1 + MAX_BLANKS as u64)
        );
        // A point far along its cache stands behind as many blanks, in a list of labels too.
        let far = |of: &str, list: &str| {
            format!(
                r#"<c:ser><c:{of}><c:{list}><c:pt idx="99"><c:v>1</c:v></c:pt></c:{list}></c:{of}></c:ser>"#
            )
        };
        assert_eq!(points("", &far("val", "numLit")), 1 + 3 * 100);
        assert_eq!(points("", &far("cat", "strLit")), 1 + 3 * 100);
        let line = "<c:trendline/>".repeat(2);
        assert_eq!(points("", &one(&line)), 21 + 2 * TRENDLINE as u64);
        // A forecast adds empty categories, and every layer has a place in each.
        let ahead = r#"<c:trendline><c:forward val="7"/></c:trendline>"#;
        assert_eq!(points("", &one(ahead)), 21 + TRENDLINE as u64 + 2 * 7);
        let far = ahead.replace('7', "1e300");
        assert_eq!(
            points("", &one(&far)),
            21 + TRENDLINE as u64 + 2 * MAX_FORECAST_CATEGORIES as u64
        );
        let dots = r#"<c:dPt><c:idx val="1"/></c:dPt>"#.repeat(7);
        assert_eq!(points("", &one(&dots)), 21 + 7);
        let labels = r#"<c:dLbl><c:idx val="1"/></c:dLbl>"#.repeat(7);
        assert_eq!(
            points("", &one(&format!("<c:dLbls>{labels}</c:dLbls>"))),
            21 + 1 + 7
        );
    }

    #[test]
    fn a_title_counts_its_runs_and_their_length() {
        let title = |runs: &str| {
            format!("<c:title><c:tx><c:rich><a:bodyPr/><a:p>{runs}</a:p></c:rich></c:tx></c:title>")
        };
        let short = "<a:r><a:t>a</a:t></a:r>";
        // The paragraph, its runs and their characters.
        assert_eq!(points(&title(short), ""), 3);
        assert_eq!(points(&title(&short.repeat(9)), ""), 1 + 9 * 2);
        let long = format!("<a:r><a:t>{}</a:t></a:r>", "a".repeat(6_400));
        assert_eq!(points(&title(&long), ""), 2 + 6_400);
    }
}

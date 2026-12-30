//! The points of a chart put into another order, as an axis of dates draws them in the order of their days.

use std::mem;
use std::sync::Arc;

use super::labels::ChartDataLabels;
use super::series::ChartSeries;

/// An order of the points of a chart, some of which it may leave out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PointOrder {
    /// The place each point had.
    places: Vec<usize>,
    /// The place each has now, by the one it had; `None` for a point left out.
    now: Vec<Option<u32>>,
}

impl PointOrder {
    /// The points that stood at `places`, no two at one, in that order.
    pub fn of(places: Vec<usize>) -> Self {
        let last = places.iter().max().map_or(0, |last| last + 1);
        let mut now = vec![None; last];
        for (place, had) in (0..).zip(&places) {
            now[*had] = Some(place);
        }
        Self { places, now }
    }

    /// The places the points had, in their order now.
    pub fn places(&self) -> &[usize] {
        &self.places
    }

    /// Where the point stands now that stood at `had`.
    fn now(&self, had: u32) -> Option<u32> {
        self.now.get(had as usize).copied().flatten()
    }

    /// The parts `had` holds of the points in this order, as far as it holds any: `lacking` for a point past its
    /// end.
    fn taken<T: Clone>(&self, had: &[T], lacking: &T) -> Vec<T> {
        let held = |place: &usize| *place < had.len();
        let count = self
            .places
            .iter()
            .rposition(held)
            .map_or(0, |last| last + 1);
        self.places[..count]
            .iter()
            .map(|place| had.get(*place).unwrap_or(lacking).clone())
            .collect()
    }

    /// The points `had` names, in this order.
    fn named(&self, had: &[usize]) -> Vec<usize> {
        let now = |had: &usize| self.now.get(*had).copied().flatten();
        let mut named: Vec<usize> = had
            .iter()
            .filter_map(|had| Some(now(had)? as usize))
            .collect();
        named.sort_unstable();
        named
    }

    /// Puts the points of `series` into this order with all each of them has of its own. A point a series holds
    /// no value for is a blank of it.
    pub fn put(&self, series: &mut ChartSeries<'_>) {
        series.values = self.taken(&series.values, &f64::NAN);
        series.blanks = self.named(&series.blanks);
        series.not_available = self.named(&series.not_available);
        let numbered = [&mut series.x_values, &mut series.bubble_sizes];
        for numbers in numbered.into_iter().flatten() {
            *numbers = self.taken(numbers, &f64::NAN);
        }
        for formats in [
            &mut series.value_formats,
            &mut series.x_formats,
            &mut series.size_formats,
        ] {
            formats.own = self.taken(&formats.own, &None);
        }
        if let Some(range) = &mut series.label_range {
            *range = self.taken(range, &None);
        }
        for bars in &mut series.error_bars {
            bars.plus = self.taken(&bars.plus, &0.0);
            bars.minus = self.taken(&bars.minus, &0.0);
        }
        let points = mem::take(&mut series.data_points).into_iter();
        series.data_points = points
            .filter_map(|mut point| {
                point.idx = self.now(point.idx)?;
                Some(point)
            })
            .collect();
        series.data_points.sort_by_key(|point| point.idx);
        if let Some(labels) = &mut series.data_labels {
            self.put_labels(labels);
        }
    }

    /// Puts the labels of single points of `labels` into this order.
    pub fn put_labels(&self, labels: &mut ChartDataLabels<'_>) {
        if labels.per_point.is_empty() {
            return;
        }
        let mut own: Vec<_> = labels
            .per_point
            .iter()
            .filter_map(|label| Some((self.now(label.idx)?, label)))
            .map(|(idx, label)| {
                let mut label = label.clone();
                label.idx = idx;
                label
            })
            .collect();
        own.sort_by_key(|label| label.idx);
        labels.per_point = Arc::from(own);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chart::{CellFormats, ChartDataLabel, ChartDataPoint, ChartErrorBars};

    /// A series of the values 10, 20 and 30, the second not available, with all a point has of its own.
    fn series() -> ChartSeries<'static> {
        let label = |idx| ChartDataLabel {
            idx,
            ..ChartDataLabel::default()
        };
        let point = |idx, explosion| ChartDataPoint {
            idx,
            explosion: Some(explosion),
            ..ChartDataPoint::default()
        };
        ChartSeries {
            values: vec![10.0, 20.0, 30.0],
            blanks: vec![1],
            not_available: vec![1],
            value_formats: CellFormats {
                shared: None,
                own: vec![Some("0".to_owned()), None],
            },
            label_range: Some(vec![None, Some("b".to_owned())]),
            error_bars: vec![ChartErrorBars {
                plus: vec![1.0, 2.0, 3.0],
                minus: vec![4.0],
                ..ChartErrorBars::default()
            }],
            data_points: vec![point(0, 5.0), point(2, 6.0), point(2, 7.0)],
            data_labels: Some(ChartDataLabels {
                per_point: Arc::from(vec![label(0), label(1), label(3)]),
                ..ChartDataLabels::default()
            }),
            ..ChartSeries::default()
        }
    }

    #[test]
    fn a_point_takes_all_it_has_with_it() {
        let mut series = series();
        PointOrder::of(vec![2, 1, 0]).put(&mut series);
        assert_eq!(series.values, [30.0, 20.0, 10.0]);
        assert_eq!((series.blanks, series.not_available), (vec![1], vec![1]));
        assert_eq!(series.value_formats.own, [None, None, Some("0".to_owned())]);
        assert_eq!(
            series.label_range,
            Some(vec![None, Some("b".to_owned()), None])
        );
        assert_eq!(series.error_bars[0].plus, [3.0, 2.0, 1.0]);
        assert_eq!(series.error_bars[0].minus, [0.0, 0.0, 4.0]);
        let points = series.data_points.iter().map(|p| (p.idx, p.explosion));
        // Two of one point keep the order they are written in.
        let expected = [(0, Some(6.0)), (0, Some(7.0)), (2, Some(5.0))];
        assert_eq!(points.collect::<Vec<_>>(), expected);
        let labels = series.data_labels.expect("labels");
        let labels = labels.per_point.iter().map(|label| label.idx);
        assert_eq!(labels.collect::<Vec<_>>(), [1, 2]);
    }

    #[test]
    fn a_point_left_out_takes_its_parts_away() {
        let mut series = series();
        let order = PointOrder::of(vec![0, 2]);
        order.put(&mut series);
        assert_eq!(order.places(), [0, 2]);
        assert_eq!(series.values, [10.0, 30.0]);
        assert!(series.blanks.is_empty() && series.not_available.is_empty());
        let points = series.data_points.iter().map(|p| p.idx);
        assert_eq!(points.collect::<Vec<_>>(), [0, 1, 1]);
        let labels = series.data_labels.expect("labels");
        assert_eq!(labels.per_point.len(), 1);
    }

    /// A series shorter than the chart has categories has no values past its own but between them.
    #[test]
    fn a_short_series_is_blank_between_its_values() {
        let mut series = ChartSeries {
            values: vec![1.0, 2.0],
            ..ChartSeries::default()
        };
        PointOrder::of(vec![0, 3, 1, 2]).put(&mut series);
        assert_eq!(series.values.len(), 3);
        assert_eq!((series.values[0], series.values[2]), (1.0, 2.0));
        assert!(series.values[1].is_nan());
    }
}

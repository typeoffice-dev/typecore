//! What a chart asks of its date axes: the slots of its points, their names and the numbers along them.

use std::borrow::Cow;

use typecore_model::chart::ChartData;

use super::{DATES_PAST_PAGE, DateAxis, DatedChart, cells};
use crate::chart::cartesian::category_count;
use crate::chart::common::values::point_name;
use crate::chart::context::Chart;

/// The slots of a date axis that take as long as a point: most stand empty.
const SLOTS_A_POINT: u64 = 1 << 4;

impl<'e> Chart<'_, 'e> {
    /// The chart laid out along its date axis; `None`, which draws the axis as a category axis, where it has none or
    /// the page's points do not hold its slots.
    pub(crate) fn dated(&self) -> Option<DatedChart<'e>> {
        let dated = DatedChart::of(self.data)?;
        let counts = dated.dates().into_iter().flatten().map(DateAxis::count);
        let slots = counts.max().unwrap_or(0);
        self.takes_slots(slots).then_some(dated)
    }

    /// Takes `slots` slots of a date axis from the page's points, each once for every series that
    /// may stand in it: whether they were left.
    fn takes_slots(&self, slots: usize) -> bool {
        let layers = 1 + self.series.len() as u64;
        let units = slots as u64 * layers / SLOTS_A_POINT;
        let held = self.env.sink.borrow_mut().points.take(units);
        if !held {
            self.env.note(DATES_PAST_PAGE);
        }
        held
    }

    /// The category the point `point` of a series stands in: its own, or the slot of its day from that of the first.
    pub(crate) fn category_of(&self, point: usize) -> usize {
        category_of(self.dates, point)
    }

    /// The point of the document `point` is, whose places the days of a date axis change.
    pub(crate) fn stated_place(&self, point: usize) -> usize {
        let places = self.dates.map(|dates| dates.order.places());
        places.map_or(point, |places| places.get(point).copied().unwrap_or(point))
    }

    /// The number along its category axis of the place `at` an axis across it states to cross it at: a category's own,
    /// that of the first being 1, or a day's on a date axis.
    pub(crate) fn number_at(&self, at: f64) -> f64 {
        let day = self.dates.and_then(|dates| dates.number_of(at));
        day.unwrap_or(at)
    }

    /// The number a trendline is fitted over at the place `number` along its category axis: the place itself, or on a
    /// date axis the days to there from the start of its first slot, counted from 1 as well.
    pub(crate) fn fitted_over(&self, number: f64) -> f64 {
        self.dates.map_or(number, |dates| dates.days_to(number))
    }

    /// What `draw` makes of the chart laid out along its date axes, of the chart as it is where it has none.
    pub(crate) fn along_dates<T>(&self, draw: impl FnOnce(&Chart<'_, '_>) -> T) -> T {
        match self.dated() {
            Some(dated) => draw(&self.with_dates(&dated)),
            None => draw(self),
        }
    }

    /// The names of the columns of its data table: its categories as their axis writes them, or on a date axis the
    /// names of the points ([`Self::point_name`]).
    pub(crate) fn column_names(&self) -> Cow<'_, [String]> {
        let Some(dates) = self.dates else {
            return Cow::Borrowed(&self.categories);
        };
        let numbers = &self.env.numbers;
        let name = |point| dates.name(numbers, self, point).unwrap_or_default();
        Cow::Owned((0..dates.points()).map(name).collect())
    }

    /// The names of the points of a legend that lists those of the first series, one for each of its values in the
    /// document. On a date axis the last one that has a day stands again for each that has none.
    pub(crate) fn legend_names(&self) -> Vec<String> {
        let numbers = &self.env.numbers;
        let Some(dates) = self.dates else {
            let names = self.data.point_names().into_iter();
            return names.map(|name| point_name(numbers, name)).collect();
        };
        let stated = self.stated.series.first();
        let last = dates.points().saturating_sub(1);
        let name = |point: usize| dates.name(numbers, self, point.min(last));
        (0..stated.map_or(0, |series| series.values.len()))
            .map(|point| name(point).unwrap_or_default())
            .collect()
    }

    /// The name of the point `point`, as its data label and a legend of points write it: on a date axis the first day
    /// of its slot, elsewhere what its cell holds, under the names of its groups where it stands in any.
    pub(crate) fn point_name(&self, point: usize) -> Option<Cow<'_, str>> {
        let numbers = &self.env.numbers;
        match self.dates {
            Some(dates) => dates.name(numbers, self, point).map(Cow::Owned),
            None => {
                let names = self
                    .env
                    .names
                    .get_or_init(|| cells::point_names(self.stated, numbers));
                names.get(point).map(|name| Cow::Borrowed(name.as_str()))
            }
        }
    }
}

/// The category the point `point` stands in along `dates`, its own where the axis is no date axis.
pub(crate) fn category_of(dates: Option<&DateAxis>, point: usize) -> usize {
    dates.map_or(point, |dates| dates.slot(point))
}

/// How many slots of the category axis of `chart` hold its categories: one each, or those from the first day of
/// `dates` to the last.
pub(crate) fn held_slots(chart: &ChartData<'_>, dates: Option<&DateAxis>) -> usize {
    dates.map_or_else(|| category_count(chart), DateAxis::count)
}

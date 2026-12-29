//! The date axis: where a point of a category chart whose category axis is
//! a `<c:dateAx>` stands, and what the axis labels read.
//!
//! Read from `SlideGlance/slideglance:testing/corpus/decks/probes/chart-series.pptx` slides 19 to
//! 22. A date axis lays out one slot per base time unit from the earliest
//! date to the latest, empty slots included, and stands each point in the
//! slot of its date: under `months` every date in a month shares its
//! month's slot, under `years` its year's. A line runs straight from one
//! point to the next across the empty slots between them. The labels name
//! every `majorUnit`-th slot in the axis's number format, centred on the
//! slot, and the major tick marks stand at the same step; an axis stating
//! no major unit takes the least step of its kind that leaves its labels
//! room ([`steps_of`]).
//!
//! The major tick marks and gridlines stand on the slot boundaries the major
//! steps reach, and the minor ones on the boundaries `c:minorUnit` steps of
//! `c:minorTimeUnit` reach from the first slot, except where a major one
//! stands; an axis stating no minor unit has its minor marks halfway
//! between two major ones. PowerPoint 16.114 for Mac drew a day axis with
//! major 7 days and minor 1, 2 or 7 days, a month major over 7-day minors
//! and a year major over 3-month minors so (`testing/powerpoint-probes/chart-3d`,
//! `dates`).
//!
//! The axis is drawn by handing the category renderers a chart whose
//! categories are the slots ([`DatedChart::chart`]) together with the slot
//! each point stands in ([`DatedChart::slot`]) and the boundaries its marks
//! stand on ([`DatedChart::ticks`]).

use typecore_model::chart::{AxisKind, ChartAxis, ChartData, TimeUnit};

pub(super) use self::calendar::format_date;
use self::calendar::{civil_from_days, days_from_civil, writes_time};

mod calendar;

use super::context::Chart;

/// A category chart with its date axis laid out in slots.
pub(super) struct DatedChart<'a> {
    /// The chart with one category per slot, labelled where the axis
    /// draws a label and empty elsewhere, and its category axis's tick
    /// step set to the major unit.
    pub(super) chart: ChartData<'a>,
    /// The slot of each point, by point index.
    slots: Vec<usize>,
    /// The slot boundaries the axis's tick marks and gridlines stand on.
    pub(super) ticks: DateTicks,
}

/// The slot boundaries of a date axis's tick marks and gridlines: boundary `b`
/// is where slot `b` starts, the last one where the last slot ends.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct DateTicks {
    pub(crate) major: Vec<usize>,
    /// `None` where the axis states no minor unit: its minor marks then stand
    /// halfway between two major ones.
    pub(crate) minor: Option<Vec<usize>>,
}

impl DatedChart<'_> {
    /// The slot point `index` stands in; a point the date axis read no
    /// date for keeps its index.
    pub(super) fn slot(&self, index: usize) -> usize {
        self.slots.get(index).copied().unwrap_or(index)
    }
}

/// The largest number of slots a date axis is laid out in. Beyond it the
/// axis is drawn as an ordinary category axis, one slot per point.
const MAX_SLOTS: i64 = 100_000;

/// The longest number format code a date axis writes its labels with, the
/// longest a spreadsheet accepts.
const MAX_FORMAT_CHARS: usize = 255;

/// The longest major step a date axis is walked with, in any unit: more
/// days than [`MAX_SLOTS`] years hold.
const MAX_STEP: f64 = (MAX_SLOTS * 366) as f64;

/// The slots of a date axis that take as long as a point: most stand empty.
const SLOTS_A_POINT: u64 = 1 << 4;

pub(crate) const DATES_PAST_PAGE: &str =
    "a date axis past the most points of a page, drawn as a category axis";

impl<'e> Chart<'_, 'e> {
    /// [`dated_chart`] by the step the layout chose; `None`, which draws the axis as a category
    /// axis, where the page's points do not hold its slots. The layout has taken them for a chart
    /// whose names it set, and has set the names of a category axis where they were not left.
    pub(super) fn dated(&self) -> Option<DatedChart<'e>> {
        if self.names.is_some() {
            return dated_chart(self.data, Some(self.date_step()?));
        }
        let dated = dated_chart(self.data, None)?;
        self.takes_slots(dated.chart.categories.len())
            .then_some(dated)
    }

    /// Takes `slots` slots of a date axis from the page's points, each once for every series that
    /// may stand in it: whether they were left.
    pub(super) fn takes_slots(&self, slots: usize) -> bool {
        let layers = 1 + self.series.len() as u64;
        let units = slots as u64 * layers / SLOTS_A_POINT;
        let held = self.env.sink.borrow_mut().points.take(units);
        if !held {
            self.env.note(DATES_PAST_PAGE);
        }
        held
    }
}

/// A major step of a date axis: so many of a unit.
pub(crate) type DateStep = (TimeUnit, f64);

/// The slots of a date axis.
struct DateSlots {
    /// The day of each point.
    days: Vec<i64>,
    /// The unit a slot holds.
    base: TimeUnit,
    /// The number of the first slot's unit.
    origin: i64,
    /// How many slots follow the first.
    span: i64,
}

impl DateSlots {
    /// The slots of `chart`'s category axis; `None` when it is not a date axis, its categories are
    /// not all date serials, or they lie too far apart ([`MAX_SLOTS`]).
    fn of(chart: &ChartData<'_>) -> Option<Self> {
        let axis = chart.category_axis.as_ref()?;
        if axis.kind != AxisKind::Date || chart.categories.is_empty() {
            return None;
        }
        let system = DateSystem::of(chart);
        let days: Vec<i64> = chart
            .categories
            .iter()
            .map(|c| {
                let serial = c.trim().parse::<f64>().ok().filter(|v| v.is_finite())?;
                system.day_number(serial)
            })
            .collect::<Option<_>>()?;
        let base = axis.base_time_unit.unwrap_or_else(|| automatic_base(&days));
        let origin = unit_index(base, *days.iter().min()?);
        let span = unit_index(base, *days.iter().max()?) - origin;
        (0..MAX_SLOTS).contains(&span).then_some(Self {
            days,
            base,
            origin,
            span,
        })
    }
}

/// The code `axis` writes its dates by. Every label is written through it, so a code longer than a
/// spreadsheet accepts is not used: its text would be copied into every one of up to [`MAX_SLOTS`]
/// labels.
fn date_code<'x>(axis: &'x ChartAxis<'_>) -> &'x str {
    axis.number_format
        .as_ref()
        .map(|f| f.format_code.as_str())
        .filter(|code| code.chars().count() <= MAX_FORMAT_CHARS)
        .unwrap_or("m/d/yyyy")
}

/// `value` written in the format `code` as the date of `chart` whose serial it is; `None` where `code`
/// writes no date, or a time of day, or is longer than a spreadsheet accepts.
pub(crate) fn serial_text(chart: &ChartData<'_>, code: &str, value: f64) -> Option<String> {
    if code.chars().count() > MAX_FORMAT_CHARS || writes_time(code) {
        return None;
    }
    format_date(code, DateSystem::of(chart).day_number(value)?)
}

/// What the labels of a date axis are set by: how many slots it has, its first label, and the
/// major steps it may take, the least first, each with the slots it spans.
pub(crate) struct DateSteps {
    pub(crate) slots: usize,
    pub(crate) first: String,
    /// The one the axis states, or the ones it chooses among.
    pub(crate) steps: Vec<(DateStep, f64)>,
}

/// What the labels of `chart`'s date axis are set by; `None` where it is no date axis.
pub(crate) fn date_steps(chart: &ChartData<'_>) -> Option<DateSteps> {
    let axis = chart.category_axis.as_ref()?;
    let slots = DateSlots::of(chart)?;
    let steps = match major_of(axis) {
        Some(step) => {
            let unit = axis.major_time_unit.unwrap_or(slots.base);
            vec![((unit, step), (step * slots_of(unit, slots.base)).max(1.0))]
        }
        None => steps_of(slots.base),
    };
    Some(DateSteps {
        slots: usize::try_from(slots.span + 1).ok()?,
        first: format_date(date_code(axis), unit_start(slots.base, slots.origin))
            .unwrap_or_default(),
        steps,
    })
}

/// How many `base` slots a `unit` spans, on average.
fn slots_of(unit: TimeUnit, base: TimeUnit) -> f64 {
    let days = |unit| match unit {
        TimeUnit::Days => 1.0,
        TimeUnit::Months => DAYS_OF_YEAR / 12.0,
        TimeUnit::Years => DAYS_OF_YEAR,
    };
    days(unit) / days(base)
}

/// The major unit `axis` states, held within the longest axis: a step past it lands beyond the
/// last slot after the first label, and a document's `majorUnit` of 1e300 would overflow the day
/// arithmetic.
fn major_of(axis: &ChartAxis<'_>) -> Option<f64> {
    axis.major_unit
        .filter(|u| u.is_finite() && *u >= 1.0)
        .map(|u| u.min(MAX_STEP))
}

/// The steps an axis of `base` slots may take by itself, and how many slots each spans.
///
/// PowerPoint 16.114 for Mac labelled axes of 13 to 3000 days by 1, 2, 7 and 14 days, 1, 2, 3 and 4
/// months and a year, and axes of months by 1 and 2 months
/// (`testing/powerpoint-probes/axis-readings`, `date-names` and `date-steps`).
fn steps_of(base: TimeUnit) -> Vec<(DateStep, f64)> {
    let days = [1.0, 2.0, 7.0, 14.0].map(|n| (TimeUnit::Days, n));
    let months = [1.0, 2.0, 3.0, 4.0, 6.0].map(|n| (TimeUnit::Months, n));
    let years = [1.0, 10.0, 100.0, 1000.0, 10_000.0]
        .into_iter()
        .flat_map(|ten| [ten, 2.0 * ten, 5.0 * ten])
        .map(|n| (TimeUnit::Years, n));
    let finer: Vec<DateStep> = match base {
        TimeUnit::Days => days.into_iter().chain(months).collect(),
        TimeUnit::Months => months.to_vec(),
        TimeUnit::Years => Vec::new(),
    };
    finer
        .into_iter()
        .chain(years)
        .map(|(unit, n)| ((unit, n), n * slots_of(unit, base)))
        .collect()
}

/// The days of a year, on average.
const DAYS_OF_YEAR: f64 = 365.25;

/// The chart `chart` with its date axis laid out, its major step the one it states or else
/// `automatic` ([`date_steps`]), or `None` when its category axis is not a date axis or its
/// categories are not all date serials.
pub(super) fn dated_chart<'a>(
    chart: &ChartData<'a>,
    automatic: Option<DateStep>,
) -> Option<DatedChart<'a>> {
    let axis = chart.category_axis.as_ref()?;
    let DateSlots {
        days,
        base,
        origin,
        span,
    } = DateSlots::of(chart)?;
    let index = |day: i64| unit_index(base, day);
    let count = usize::try_from(span + 1).ok()?;
    let slots: Vec<usize> = days
        .iter()
        .map(|d| usize::try_from(index(*d) - origin).unwrap_or(0))
        .collect();

    let (major_unit, major) = match (major_of(axis), automatic) {
        (Some(step), _) => (axis.major_time_unit.unwrap_or(base), Some(step)),
        (None, Some((unit, step))) => (unit, Some(step)),
        (None, None) => (base, None),
    };
    let format = date_code(axis);
    let mut labels = vec![String::new(); count];
    // Walk the major steps from the first slot's date.
    let start = unit_start(base, origin);
    let major_step = major.map_or((base, 1.0), |step| (major_unit, step));
    let walk = |(unit, step): (TimeUnit, f64), every: &mut dyn FnMut(i64, i64)| {
        let mut k: i64 = 0;
        while k <= MAX_SLOTS {
            let day = advance(start, unit, (step * k as f64).round() as i64);
            let slot = index(day) - origin;
            if slot > span + 1 || (k > 0 && slot <= 0) {
                break;
            }
            every(day, slot);
            k += 1;
        }
    };
    // Each slot boundary is marked once: a unit finer than the base reaches one boundary many
    // times, and a minor mark is looked up against the major ones in a table, not a list, so
    // the marks cost one step per boundary whatever the axis states.
    let mut major_at = vec![false; count + 1];
    let mut major_ticks = Vec::new();
    walk(major_step, &mut |day, slot| {
        if let Ok(slot) = usize::try_from(slot) {
            if let (Some(label), Some(text)) = (labels.get_mut(slot), format_date(format, day)) {
                *label = text;
            }
            if let Some(taken) = major_at.get_mut(slot).filter(|t| !**t) {
                *taken = true;
                major_ticks.push(slot);
            }
        }
    });
    let minor_ticks = axis
        .minor_unit
        .filter(|u| u.is_finite() && *u >= 1.0)
        .map(|step| {
            let mut taken = major_at.clone();
            let mut out = Vec::new();
            walk(
                (axis.minor_time_unit.unwrap_or(base), step.min(MAX_STEP)),
                &mut |_, slot| {
                    let Ok(slot) = usize::try_from(slot) else {
                        return;
                    };
                    if let Some(seen) = taken.get_mut(slot)
                        && !*seen
                    {
                        *seen = true;
                        out.push(slot);
                    }
                },
            );
            out
        });
    let step = match major {
        Some(step) if major_unit == base => Some(step.round() as u32),
        _ => None,
    };

    let mut dated = chart.clone();
    dated.categories = labels;
    if let Some(cat_axis) = dated.category_axis.as_mut() {
        // The labels are already chosen, one per major step.
        cat_axis.tick_label_skip = None;
        if cat_axis.tick_mark_skip.is_none() {
            cat_axis.tick_mark_skip = step;
        }
    }
    Some(DatedChart {
        chart: dated,
        slots,
        ticks: DateTicks {
            major: major_ticks,
            minor: minor_ticks,
        },
    })
}

/// The base unit a date axis stating none counts in: days when two dates
/// are under four weeks apart, months when under a year, years otherwise.
fn automatic_base(days: &[i64]) -> TimeUnit {
    let mut sorted = days.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    let closest = sorted.windows(2).map(|w| w[1] - w[0]).min();
    match closest {
        Some(gap) if gap < 28 => TimeUnit::Days,
        Some(gap) if gap < 365 => TimeUnit::Months,
        Some(_) => TimeUnit::Years,
        None => TimeUnit::Days,
    }
}

/// The running number of the unit `day` falls in: the day itself, its
/// month counted from year 0, or its year.
fn unit_index(unit: TimeUnit, day: i64) -> i64 {
    let (y, m, _) = civil_from_days(day);
    match unit {
        TimeUnit::Days => day,
        TimeUnit::Months => y * 12 + i64::from(m) - 1,
        TimeUnit::Years => y,
    }
}

/// The first day of unit number `index` (see [`unit_index`]).
fn unit_start(unit: TimeUnit, index: i64) -> i64 {
    match unit {
        TimeUnit::Days => index,
        TimeUnit::Months => {
            let month = u32::try_from(index.rem_euclid(12) + 1).unwrap_or(1);
            days_from_civil(index.div_euclid(12), month, 1)
        }
        TimeUnit::Years => days_from_civil(index, 1, 1),
    }
}

/// `day` moved on by `n` units, a month or a year keeping its day of the
/// month where the target month has it.
fn advance(day: i64, unit: TimeUnit, n: i64) -> i64 {
    let (y, m, d) = civil_from_days(day);
    match unit {
        TimeUnit::Days => day + n,
        TimeUnit::Months => {
            let index = y * 12 + i64::from(m) - 1 + n;
            let month = u32::try_from(index.rem_euclid(12) + 1).unwrap_or(1);
            days_from_civil(index.div_euclid(12), month, d)
        }
        TimeUnit::Years => days_from_civil(y + n, m, d),
    }
}

/// Which day a chart's date serial 0 is.
#[derive(Clone, Copy)]
struct DateSystem {
    from_1904: bool,
}

impl DateSystem {
    fn of(chart: &ChartData<'_>) -> Self {
        Self {
            from_1904: chart.date_1904.unwrap_or(true),
        }
    }

    /// The day number (days since 1970-01-01) of `serial`'s date, the
    /// fraction of a day dropped.
    fn day_number(self, serial: f64) -> Option<i64> {
        let whole = serial.floor();
        if !(-1.0e7..1.0e7).contains(&whole) {
            return None;
        }
        let whole = whole as i64;
        Some(if self.from_1904 {
            days_from_civil(1904, 1, 1) + whole
        } else if whole < 61 {
            // The 1900 system counts a 29 February 1900 that never was,
            // so the serials before it start a day later.
            days_from_civil(1899, 12, 31) + whole
        } else {
            days_from_civil(1899, 12, 30) + whole
        })
    }
}

#[cfg(test)]
mod tests;

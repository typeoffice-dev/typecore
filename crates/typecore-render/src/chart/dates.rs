//! The date axis: where a point of a category chart whose category axis is
//! a `<c:dateAx>` stands, and what the axis labels read.
//!
//! Read from `SlideGlance/slideglance:testing/corpus/decks/probes/chart-series.pptx` slides 19 to
//! 22. A date axis lays out one slot per base time unit from the earliest
//! date to the latest, empty slots included, and stands each point in the
//! slot of its date: under `months` every date in a month shares its
//! month's slot, under `years` its year's. A line runs straight from one
//! point to the next across the empty slots between them. The labels name
//! every `majorUnit`-th slot (every slot when the axis states none) in the
//! axis's number format, centred on the slot, and the major tick marks
//! stand at the same step.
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

use std::fmt::Write as _;

use typecore_model::chart::{AxisKind, ChartData, TimeUnit};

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

/// The chart `chart` with its date axis laid out, or `None` when its
/// category axis is not a date axis or its categories are not all date
/// serials.
pub(super) fn dated_chart<'a>(chart: &ChartData<'a>) -> Option<DatedChart<'a>> {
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
    let first = *days.iter().min()?;
    let last = *days.iter().max()?;
    let base = axis.base_time_unit.unwrap_or_else(|| automatic_base(&days));
    let index = |day: i64| unit_index(base, day);
    let origin = index(first);
    let span = index(last) - origin;
    if !(0..MAX_SLOTS).contains(&span) {
        return None;
    }
    let count = usize::try_from(span + 1).ok()?;
    let slots: Vec<usize> = days
        .iter()
        .map(|d| usize::try_from(index(*d) - origin).unwrap_or(0))
        .collect();

    // A step past the longest axis lands beyond the last slot after the
    // first label, so it is held there: a document's `majorUnit` of 1e300
    // would otherwise overflow the day arithmetic.
    let major = axis
        .major_unit
        .filter(|u| u.is_finite() && *u >= 1.0)
        .map(|u| u.min(MAX_STEP));
    let major_unit = axis.major_time_unit.unwrap_or(base);
    // Every label is written through the code, so a code longer than a
    // spreadsheet accepts is not used: its text would be copied into
    // every one of up to `MAX_SLOTS` labels.
    let format = axis
        .number_format
        .as_ref()
        .map(|f| f.format_code.as_str())
        .filter(|code| code.chars().count() <= MAX_FORMAT_CHARS)
        .unwrap_or("m/d/yyyy");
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

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const WEEKDAYS: [&str; 7] = [
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
];

/// `day` (days since 1970-01-01) written through the spreadsheet date
/// format `code`: `yyyy` `yy`, `mmmm` `mmm` `mm` `m`, `dddd` `ddd` `dd`
/// `d`, quoted text and `\`-escaped characters, any other character as
/// itself. The first section of a sectioned code is used. Returns `None`
/// for a code that names no date part, which is a number format.
pub(super) fn format_date(code: &str, day: i64) -> Option<String> {
    let code = code.split(';').next().unwrap_or(code);
    let (y, m, d) = civil_from_days(day);
    let month = usize::try_from(m.saturating_sub(1)).ok()?;
    let weekday = usize::try_from(day.rem_euclid(7)).ok()?;
    let mut out = String::new();
    let mut dated = false;
    let chars: Vec<char> = code.chars().collect();
    let mut i = 0;
    while let Some(&c) = chars.get(i) {
        // Only a date part reads its run of letters; any other character
        // stands for itself, so a long run of one is walked once.
        let run = if matches!(c.to_ascii_lowercase(), 'y' | 'm' | 'd') {
            chars[i..]
                .iter()
                .take_while(|x| x.eq_ignore_ascii_case(&c))
                .count()
        } else {
            1
        };
        match c.to_ascii_lowercase() {
            '"' => {
                let close = chars[i + 1..].iter().position(|x| *x == '"');
                let end = close.map_or(chars.len(), |p| i + 1 + p);
                out.extend(&chars[i + 1..end]);
                i = end + 1;
                continue;
            }
            '\\' => {
                if let Some(next) = chars.get(i + 1) {
                    out.push(*next);
                }
                i += 2;
                continue;
            }
            '[' => {
                // A locale, colour or condition: drawn as nothing.
                let close = chars[i..].iter().position(|x| *x == ']');
                i = close.map_or(chars.len(), |p| i + p + 1);
                continue;
            }
            'y' => {
                dated = true;
                if run <= 2 {
                    let _ = write!(out, "{:02}", y.rem_euclid(100));
                } else {
                    let _ = write!(out, "{y}");
                }
            }
            'm' => {
                dated = true;
                match run {
                    1 => out.push_str(&m.to_string()),
                    2 => {
                        let _ = write!(out, "{m:02}");
                    }
                    3 => out.push_str(MONTHS[month].get(..3)?),
                    5 => out.push_str(MONTHS[month].get(..1)?),
                    _ => out.push_str(MONTHS[month]),
                }
            }
            'd' => {
                dated = true;
                match run {
                    1 => out.push_str(&d.to_string()),
                    2 => {
                        let _ = write!(out, "{d:02}");
                    }
                    3 => out.push_str(WEEKDAYS[weekday].get(..3)?),
                    _ => out.push_str(WEEKDAYS[weekday]),
                }
            }
            _ => {
                out.push(c);
                i += 1;
                continue;
            }
        }
        i += run;
    }
    dated.then_some(out)
}

/// The civil date `(year, month, day)` of day number `z` (days since
/// 1970-01-01), by Howard Hinnant's `civil_from_days`.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (
        y,
        u32::try_from(m).unwrap_or(1),
        u32::try_from(d).unwrap_or(1),
    )
}

/// The day number of the civil date `(y, m, d)`, a day past the end of the
/// month carried into the next (`days_from_civil`, Howard Hinnant).
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let m = i64::from(m);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests;

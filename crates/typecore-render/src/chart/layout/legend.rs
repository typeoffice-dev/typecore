//! How a legend lays its entries out, how large its box is and where it stands.
//!
//! Every rule here was read from what PowerPoint 16.114 for Mac drew of the charts of
//! `testing/powerpoint-probes/side-legend`: legends of 1 to 20 names of one to 110 words, at 8 to
//! 44 pt in Calibri, Arial and Malgun Gothic, in frames of 200 to 648 by 18 to 436 pt, at each side
//! of the plot and in boxes a layout of the legend's own states. Its boxes, keys, words and line
//! breaks stand within 0.33 pt of them.

use typecore_model::chart::LegendPosition;

use crate::chart::common::breaks::{NameLine, block};
use crate::chart::common::legend::{LegendText, legend_entries, legend_text};
use crate::chart::common::pt_px;
use crate::chart::context::Chart;
use crate::chart::layout_metrics::EDGE;
use crate::chart::scale::{Rect, resolve_layout};
use crate::error::RenderError;

/// A row of entries is its lines, each this share of the face's single line, and 3 pt over and
/// under them.
const ROW_LINE_SHARE: f64 = 0.9898;
const ROW_PAD_PT: f64 = 3.0;
/// The share of the face's single line that every line of a row needs for the row to find room.
const LEAST_LINE_SHARE: f64 = 0.87;

/// A legend up the side takes at most a third of the frame's width and nine tenths of the height
/// under the title; one along the top or the foot nine tenths of the width and half of that height.
const SIDE_WIDTH_SHARE: f64 = 1.0 / 3.0;
const SIDE_HEIGHT_SHARE: f64 = 0.9;
const ALONG_WIDTH_SHARE: f64 = 0.9;
const ALONG_HEIGHT_SHARE: f64 = 0.5;

/// How much less than the room of an entry its key and a line of its name take at most, and the
/// widest entry of a column as the others are placed by it.
const LINE_END_PT: f64 = 1.5;
const COLUMN_END_PT: f64 = 3.0;

/// What the box of a column up the side adds to its widest entry, and how far in the keys' column
/// starts.
const COLUMN_PAD_PT: f64 = 6.0;
const COLUMN_START_PT: f64 = 2.25;

/// How much wider than its entries the box of one row is, and how far past the gap before it an
/// entry of a row starts; how far in the first column of several rows does.
const ROW_SPREAD: f64 = 1.2;
const ROW_START_PT: f64 = 0.75;
/// What the last row of several along the top or the foot is lower than the others.
const LAST_ROW_CUT_PT: f64 = 1.5;

/// In a box a layout states, every column is at least this much wider than the widest entry, the
/// entries stand this much left of the middle of theirs, and the box this much right of its place.
const STATED_COLUMN_ROOM_PT: f64 = 3.75;
const STATED_SHIFT_PT: f64 = 0.75;

/// The height of the box of a legend up the side of a frame too low for one row.
const EMPTY_PT: f64 = 4.0;

/// How far under the title band a legend at the corner stands: like any other where it takes at
/// most a third of the height left there, else lower.
const CORNER_SHARE: f64 = 1.0 / 3.0;
const HIGH_CORNER_EDGE: f64 = 2.0 * EDGE;

/// An entry of a legend where it is drawn, px from the top left of the legend's box.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Seat {
    /// Which of the legend's entries it is.
    pub entry: usize,
    /// Where the column of its key starts.
    pub x: f64,
    /// The middle of its key and of the first line of its name.
    pub middle: f64,
    /// The lines of its name.
    pub lines: Vec<NameLine>,
}

/// A legend as it is laid out.
#[derive(Debug, Clone)]
pub(crate) struct LegendLayout {
    /// The box the automatic layout gives it, whose room the plot leaves whatever a layout of the
    /// legend's own states.
    pub area: Rect,
    /// The box it is drawn in.
    pub placed: Rect,
    /// Whether a legend at the corner is so high that the plot stands beside it, not under it.
    pub beside: bool,
    /// The entries that find room, in their order.
    pub seats: Vec<Seat>,
    /// What its names are drawn in.
    pub text: LegendText,
}

/// The legend of `chart` in its frame, `w` by `h` px, under a title band that ends at `top`.
pub(super) fn legend_layout(
    chart: &Chart<'_, '_>,
    (w, h): (f64, f64),
    top: f64,
) -> Result<Option<LegendLayout>, RenderError> {
    let Some(legend) = chart.legend.as_ref() else {
        return Ok(None);
    };
    let entries = legend_entries(chart)?;
    if entries.is_empty() {
        return Ok(None);
    }
    let text = legend_text(chart, legend, &entries)?;
    let measure = |line: &str| chart.measure(&text.look, line);
    let names = Names {
        text: &text,
        names: entries.iter().map(|entry| entry.label.as_str()).collect(),
        measure: &measure,
    };
    let left = h - top;
    let along = matches!(legend.position, LegendPosition::T | LegendPosition::B);
    let automatic = if along {
        names.along(w, left)
    } else {
        names.up_the_side(w, left)
    };
    let (lw, lh) = (automatic.w, automatic.h);
    let beside = lh > (left - EDGE) * CORNER_SHARE;
    let (x, y) = match legend.position {
        LegendPosition::R => (w - EDGE - lw, top + (left - lh) / 2.0),
        LegendPosition::L => (EDGE, top + (left - lh) / 2.0),
        LegendPosition::T => ((w - lw) / 2.0, top + EDGE),
        LegendPosition::B => ((w - lw) / 2.0, (h - EDGE - lh).max(0.0)),
        LegendPosition::Tr if beside => (w - EDGE - lw, top + HIGH_CORNER_EDGE),
        LegendPosition::Tr => (w - EDGE - lw, top + EDGE),
    };
    let area = Rect::new(x, y, lw, lh);
    let mut placed = resolve_layout(legend.layout.as_ref(), w, h, area);
    let sized = legend
        .layout
        .as_ref()
        .is_some_and(|layout| layout.width.is_some() && layout.height.is_some());
    let seats = if sized {
        placed.x += pt_px(STATED_SHIFT_PT);
        names.within(placed.w, placed.h)
    } else {
        automatic.seats
    };
    Ok(Some(LegendLayout {
        area,
        placed,
        beside,
        seats,
        text,
    }))
}

/// The names of a legend and what sets them.
struct Names<'c> {
    text: &'c LegendText,
    names: Vec<&'c str>,
    /// How wide a line of a name is, px.
    measure: &'c dyn Fn(&str) -> f64,
}

/// The entries of an automatic legend and the size of its box, px.
struct Block {
    w: f64,
    h: f64,
    seats: Vec<Seat>,
}

/// A name in its lines.
struct Entry {
    at: usize,
    lines: Vec<NameLine>,
    /// The column of the key and the widest line, px.
    width: f64,
}

impl Names<'_> {
    /// The height of a line in a row, px.
    fn row_line(&self) -> f64 {
        ROW_LINE_SHARE * self.text.line.height()
    }

    /// The height of a row whose names have `lines` lines, px.
    fn row(&self, lines: usize) -> f64 {
        2.0 * pt_px(ROW_PAD_PT) + lines as f64 * self.row_line()
    }

    /// The middle of the first line of a row, px from its top.
    fn first_line(&self) -> f64 {
        pt_px(ROW_PAD_PT) + self.row_line() / 2.0
    }

    /// How many rows whose names have `lines` lines find room in `high` px.
    fn rows_in(&self, high: f64, lines: usize) -> usize {
        (high / (lines as f64 * LEAST_LINE_SHARE * self.text.line.height())).floor() as usize
    }

    /// The width of each entry whose name stands on the lines it states, px.
    fn whole(&self) -> Vec<f64> {
        let widest = |name: &&str| name.lines().map(self.measure).fold(0.0, f64::max);
        let names = self.names.iter();
        names.map(|name| self.text.key + widest(name)).collect()
    }

    /// The entries, their names in lines that take at most `wide` px with the key, as many as
    /// `high` px hold.
    fn set(&self, wide: f64, high: f64) -> Vec<Entry> {
        let room = wide - pt_px(LINE_END_PT) - self.text.key;
        let most = ((high - pt_px(ROW_PAD_PT)) / self.row_line()).floor() as usize;
        let names = self.names.iter().enumerate();
        names
            .map(|(at, name)| {
                let lines = block(name, room, most, self.measure);
                let widest = lines.iter().map(|line| (self.measure)(line.own()));
                Entry {
                    at,
                    width: self.text.key + widest.fold(0.0, f64::max),
                    lines,
                }
            })
            .collect()
    }

    /// One row of `entries` in `wide` px, the room they leave in equal gaps before, between and
    /// after them, the first line's middle at `middle`.
    fn one_row(entries: Vec<Entry>, wide: f64, middle: f64) -> Vec<Seat> {
        let taken: f64 = entries.iter().map(|entry| entry.width).sum();
        let gap = ((wide - taken) / (entries.len() + 1) as f64).max(0.0);
        let mut next = gap + pt_px(ROW_START_PT);
        let seat = |entry: Entry| {
            let x = next;
            next += entry.width + gap;
            Seat {
                entry: entry.at,
                x,
                middle,
                lines: entry.lines,
            }
        };
        entries.into_iter().map(seat).collect()
    }

    /// The entries one under another up the side of a plot in a frame `frame` px wide, `high` px
    /// of it under the title.
    ///
    /// Every row is as high as the highest while they find room together, then as high as its own
    /// name needs; the entries from the first that finds none are left out.
    fn up_the_side(&self, frame: f64, high: f64) -> Block {
        let wide = frame * SIDE_WIDTH_SHARE;
        let high = high * SIDE_HEIGHT_SHARE;
        let limit = high + pt_px(ROW_PAD_PT);
        let entries = self.set(wide, high);
        let widest = widest(&entries).min(wide - pt_px(COLUMN_END_PT));
        let highest = self.row(most_lines(&entries));
        let mut foot = 0.0;
        let mut seats = Vec::new();
        for entry in entries {
            let own = self.row(entry.lines.len());
            let row = if foot + highest <= limit {
                highest
            } else {
                own
            };
            if foot + row > limit {
                break;
            }
            seats.push(Seat {
                entry: entry.at,
                x: pt_px(COLUMN_START_PT),
                middle: foot + self.first_line(),
                lines: entry.lines,
            });
            foot += row;
        }
        Block {
            w: widest + pt_px(COLUMN_PAD_PT),
            h: foot.max(pt_px(EMPTY_PT)),
            seats,
        }
    }

    /// The entries along the top or the foot of a frame `frame` px wide, `high` px of it under the
    /// title.
    ///
    /// They stand in one row where they fit beside one another, else in the fewest columns that need
    /// no more rows than the most columns would, each as wide as the widest entry. Rows that start
    /// past the middle of the height are left out, and the box ends a row of one line after the last
    /// one drawn.
    fn along(&self, frame: f64, high: f64) -> Block {
        let wide = frame * ALONG_WIDTH_SHARE;
        let high = high * ALONG_HEIGHT_SHARE;
        let mut entries = self.set(wide, high);
        let highest = self.row(most_lines(&entries));
        let whole: f64 = self.whole().iter().sum();
        if whole <= wide {
            let w = (ROW_SPREAD * whole).min(wide);
            return Block {
                w,
                h: highest,
                seats: Self::one_row(entries, w, self.first_line()),
            };
        }
        let column = widest(&entries);
        let columns = fitting(wide, column);
        let rows = entries.len().div_ceil(columns);
        let room = self.rows_in(high, most_lines(&entries));
        if rows.min(room) <= 1 {
            entries.truncate(columns);
            return Block {
                w: wide,
                h: highest,
                seats: Self::one_row(entries, wide, self.first_line()),
            };
        }
        let columns = entries.len().div_ceil(rows);
        let started = 1 + ((high - pt_px(ROW_PAD_PT)) / highest).floor() as usize;
        let drawn = rows.min(room).min(started);
        let above = rows.min(drawn + 1) - 1;
        entries.truncate(drawn * columns);
        let seat = |entry: Entry| Seat {
            entry: entry.at,
            x: pt_px(ROW_START_PT) + (entry.at % columns) as f64 * column,
            middle: (entry.at / columns) as f64 * highest + self.first_line(),
            lines: entry.lines,
        };
        Block {
            w: columns as f64 * column,
            h: above as f64 * highest + self.row(1) - pt_px(LAST_ROW_CUT_PT),
            seats: entries.into_iter().map(seat).collect(),
        }
    }

    /// The entries in a box `wide` by `high` px that a layout states.
    ///
    /// They stand in one row where they fit beside one another, whatever side the legend is on, else
    /// in columns that share the width, as few as need no more rows than the most would, in rows that
    /// share the height. Rows that find no room are left out; the widest entry of all, drawn or not,
    /// stands in the middle of its column and the others start under it.
    fn within(&self, wide: f64, high: f64) -> Vec<Seat> {
        let middle = |of: f64, lines: usize| of - (lines - 1) as f64 * self.row_line() / 2.0;
        let whole = self.whole();
        if whole.iter().sum::<f64>() <= wide {
            let entries = self.set(f64::INFINITY, high);
            let middle = middle(high / 2.0, most_lines(&entries));
            return Self::one_row(entries, wide, middle);
        }
        let count = whole.len();
        let least = whole.into_iter().fold(0.0, f64::max) + pt_px(STATED_COLUMN_ROOM_PT);
        let columns = count.div_ceil(count.div_ceil(fitting(wide, least)));
        let column = wide / columns as f64;
        let mut entries = self.set(column, high);
        let lines = most_lines(&entries);
        let rows = count.div_ceil(columns).min(self.rows_in(high, lines));
        if rows <= 1 {
            entries.truncate(columns);
            return Self::one_row(entries, wide, middle(high / 2.0, lines));
        }
        let taken = widest(&entries).min(column - pt_px(COLUMN_END_PT));
        entries.truncate(rows * columns);
        let start = (column - taken) / 2.0 - pt_px(STATED_SHIFT_PT);
        let row = high / rows as f64;
        let seat = |entry: Entry| Seat {
            entry: entry.at,
            x: (entry.at % columns) as f64 * column + start,
            middle: middle(((entry.at / columns) as f64 + 0.5) * row, lines),
            lines: entry.lines,
        };
        entries.into_iter().map(seat).collect()
    }
}

/// The width of the widest of `entries`, px.
fn widest(entries: &[Entry]) -> f64 {
    entries.iter().map(|entry| entry.width).fold(0.0, f64::max)
}

/// The most lines a name of `entries` has.
fn most_lines(entries: &[Entry]) -> usize {
    let lines = entries.iter().map(|entry| entry.lines.len());
    lines.max().unwrap_or(1)
}

/// How many columns `column` px wide `wide` px hold, at least one.
fn fitting(wide: f64, column: f64) -> usize {
    ((wide / column).floor() as usize).max(1)
}

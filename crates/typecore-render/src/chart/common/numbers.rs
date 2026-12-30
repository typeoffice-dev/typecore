//! The numbers of a chart written by the codes it states.
//!
//! A code is read once for all the numbers it writes, however many they are. `General`, a missing code and one that is
//! none write a number in the room it has where it stands: a label and a name, the labels of a value axis, a cell of
//! the data table and an equation have rooms of their own. PowerPoint 16.114 for Mac, `testing/powerpoint-probes/number-formats`
//! of the `TypeSlides` builder.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use typecore_color::{ResolvedColor, Rgb};
use typecore_data::number_format::{DateSystem, General, NumberFormat, Region, Writing};
use typecore_model::chart::ChartData;

use crate::chart::dates::date_system;

/// What a cell holding `#N/A` is written as.
const NOT_AVAILABLE: &str = "#N/A";

/// What a share of the whole is written by whose label states no code, or `General`.
const SHARE: &str = "0%";

/// Words of a chart, in the colour the code of a number among them states.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Written {
    pub text: String,
    pub color: Option<ResolvedColor>,
}

/// What the numbers of one chart are written with.
#[derive(Debug, Default)]
pub(crate) struct Numbers {
    region: Region,
    dates: DateSystem,
    /// Whether the chart is an extended one, which reads fewer codes.
    extended: bool,
    /// The codes read so far, `None` for one that is none.
    read: RefCell<HashMap<String, Option<Rc<NumberFormat>>>>,
}

impl Numbers {
    /// Those of `chart`, in the forms of the region of its language, that of the document's text, `language`, where it
    /// states none.
    pub(crate) fn of(chart: &ChartData<'_>, language: Option<&str>) -> Self {
        Self {
            region: Region::of(chart.language.as_deref().or(language)),
            dates: date_system(chart),
            ..Self::default()
        }
    }

    /// Those of an extended chart in a document of `language`.
    pub(crate) fn extended(language: Option<&str>) -> Self {
        Self {
            region: Region::of(language),
            dates: DateSystem::From1899,
            extended: true,
            ..Self::default()
        }
    }

    /// `value` in a label or a name.
    pub(crate) fn in_label(&self, value: f64, code: Option<&str>) -> Written {
        self.write(value, code, General::LABEL)
    }

    /// The text of [`Self::in_label`].
    pub(crate) fn text(&self, value: f64, code: Option<&str>) -> String {
        self.in_label(value, code).text
    }

    /// `share` of the whole in a label: in whole percents where `code` is `General` alone or none.
    pub(crate) fn share(&self, share: f64, code: Option<&str>) -> String {
        let stated = code.filter(|code| self.form(code).is_some());
        self.text(share, stated.or(Some(SHARE)))
    }

    /// `value` beside a tick of a value axis.
    pub(crate) fn on_axis(&self, value: f64, code: Option<&str>) -> Written {
        self.write(value, code, General::AXIS)
    }

    /// `value` in a cell of the data table.
    pub(crate) fn in_table(&self, value: f64, code: Option<&str>) -> String {
        self.write(value, code, General::TABLE).text
    }

    /// `value` in the equation of a trendline.
    pub(crate) fn in_equation(&self, value: f64, code: Option<&str>) -> String {
        self.write(value, code, General::EQUATION).text
    }

    /// Whether `code` writes a part of a date.
    pub(crate) fn writes_date(&self, code: &str) -> bool {
        self.format(code).is_some_and(|format| format.writes_date())
    }

    /// Whether `code` gives a number no form of its own: `General` alone, a missing code and one that is none.
    pub(crate) fn is_general(&self, code: Option<&str>) -> bool {
        code.is_none_or(|code| self.form(code).is_none())
    }

    /// `value` by `code`, or by `general` where that is `General` alone or none. A value whose section writes a date and
    /// that counts none is written as nothing.
    fn write(&self, value: f64, code: Option<&str>, general: General) -> Written {
        if value.is_nan() {
            return Written {
                text: NOT_AVAILABLE.to_owned(),
                color: None,
            };
        }
        if value.is_infinite() {
            return Written::default();
        }
        let Some(format) = code.and_then(|code| self.form(code)) else {
            return Written {
                text: general.number(value),
                color: None,
            };
        };
        let by = Writing {
            dates: self.dates,
            general: General::LABEL,
        };
        let written = format.write(value, &by).unwrap_or_default();
        Written {
            text: written.text,
            color: written
                .color
                .map(|[red, green, blue]| ResolvedColor::opaque(Rgb::new(red, green, blue))),
        }
    }

    /// `code` read where it is one that gives a number a form of its own; `None` for `General` alone.
    fn form(&self, code: &str) -> Option<Rc<NumberFormat>> {
        self.format(code).filter(|format| !format.is_general())
    }

    /// `code` read, once for the chart; `None` where it is none.
    fn format(&self, code: &str) -> Option<Rc<NumberFormat>> {
        if let Some(read) = self.read.borrow().get(code) {
            return read.clone();
        }
        let read = if self.extended {
            NumberFormat::read_extended(code, self.region)
        } else {
            NumberFormat::read(code, self.region)
        };
        let read = read.ok().map(Rc::new);
        self.read.borrow_mut().insert(code.to_owned(), read.clone());
        read
    }
}

#[cfg(test)]
mod tests;

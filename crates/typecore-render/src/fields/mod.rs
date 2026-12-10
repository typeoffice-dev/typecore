//! What an `a:fld` prints: the number of the unit it stands on (a page), and a date or a time in the form
//! PowerPoint prints for the field run's language (SlideGlance 1's
//! `slide_context.rs` and `date_fields.rs`).
//!
//! Datetime fields are deterministic: the caller supplies the [`Timestamp`],
//! and the formatters read the run's language and no locale database, so the
//! same input always prints the same text. Without a timestamp a datetime
//! field prints nothing here and the caller draws the text the file stores
//! in the field, which is what the authoring application last printed there.

mod dates;

use dates::format_datetime;

/// The field type `a:fld type="slidenum"` names.
pub const FIELD_SLIDE_NUMBER: &str = "slidenum";

/// A calendar timestamp for `datetime{N}` fields, broken into components so
/// the renderer never reads a system clock or a locale database.
///
/// `year` is the full Gregorian year, `month` 1 to 12, `day` 1 to 31
/// (caller-validated), `hour` 0 to 23, `minute` and `second` 0 to 59, and
/// `weekday` 0 for Monday to 6 for Sunday (ISO 8601).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timestamp {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
    pub weekday: u8,
}

/// What `slidenum` prints on a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageNumber {
    /// The unit's number: its 1-based position shifted by the first number the document
    /// states, so a document starting at 0 prints `0` on its first unit.
    Of(u32),
    /// The page is a template of units and stands at no position (a master, a layout): the
    /// field prints [`NUMBER_MARK`], as PowerPoint 16.114 shows it on a master (measured).
    Template,
}

impl PageNumber {
    /// The text a `slidenum` field prints.
    #[must_use]
    pub fn text(self) -> String {
        match self {
            PageNumber::Of(number) => number.to_string(),
            PageNumber::Template => NUMBER_MARK.to_owned(),
        }
    }
}

/// What a `slidenum` field prints on a template page.
pub const NUMBER_MARK: &str = "\u{2039}#\u{203a}";

/// What a page's fields print from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FieldContext {
    /// What `slidenum` prints.
    pub slide_number: PageNumber,
    /// The caller's timestamp for datetime fields; `None` prints the stored
    /// text.
    pub timestamp: Option<Timestamp>,
}

/// What a field of `field_type` in a run of language `lang` prints, or `None`
/// for a field this module does not print (an unknown type, a datetime field
/// with no timestamp), whose stored text the caller draws.
#[must_use]
pub fn format_field(field_type: &str, lang: Option<&str>, ctx: &FieldContext) -> Option<String> {
    if field_type == FIELD_SLIDE_NUMBER {
        return Some(ctx.slide_number.text());
    }
    format_datetime(field_type, lang, &ctx.timestamp?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ts() -> Timestamp {
        // 2026-01-02 (Friday) 13:04:05: distinguishable in every variant.
        Timestamp {
            year: 2026,
            month: 1,
            day: 2,
            hour: 13,
            minute: 4,
            second: 5,
            weekday: 4,
        }
    }

    fn ctx(slide_number: u32, timestamp: Option<Timestamp>) -> FieldContext {
        FieldContext {
            slide_number: PageNumber::Of(slide_number),
            timestamp,
        }
    }

    #[test]
    fn slidenum_substitution() {
        assert_eq!(
            format_field(FIELD_SLIDE_NUMBER, None, &ctx(7, None)).as_deref(),
            Some("7")
        );
    }

    #[test]
    fn a_template_page_prints_the_number_mark() {
        let template = FieldContext {
            slide_number: PageNumber::Template,
            timestamp: None,
        };
        assert_eq!(
            format_field(FIELD_SLIDE_NUMBER, None, &template).as_deref(),
            Some("\u{2039}#\u{203a}")
        );
    }

    #[test]
    fn unknown_field_returns_none() {
        assert_eq!(format_field("unrecognized", None, &ctx(1, None)), None);
    }

    #[test]
    fn datetime_without_timestamp_returns_none() {
        for v in [
            "datetime",
            "datetime1",
            "datetime2",
            "datetime3",
            "datetime4",
            "datetime5",
            "datetime6",
            "datetime7",
            "datetime8",
            "datetime9",
            "datetime10",
            "datetime11",
            "datetime12",
            "datetime13",
        ] {
            assert!(
                format_field(v, None, &ctx(1, None)).is_none(),
                "{v} unexpectedly substituted"
            );
        }
    }

    /// The field run's language reaches the table: one timestamp prints the
    /// English, the German and the Korean short and long dates.
    #[test]
    fn the_run_language_picks_the_table() {
        let c = ctx(7, Some(ts()));
        assert_eq!(
            format_field("datetime1", None, &c).as_deref(),
            Some("1/2/26")
        );
        assert_eq!(
            format_field("datetime1", Some("de-DE"), &c).as_deref(),
            Some("02.01.26")
        );
        assert_eq!(
            format_field("datetime4", Some("ko-KR"), &c).as_deref(),
            Some("2026년 1월 2일")
        );
        assert_eq!(
            format_field("datetime8", None, &c).as_deref(),
            Some("1/2/26 1:04 PM")
        );
        assert_eq!(
            format_field("datetime10", Some("ja-JP"), &c).as_deref(),
            Some("13:04")
        );
    }

    #[test]
    fn a_twelve_hour_clock_turns_at_midnight_and_noon() {
        let mut midnight = ts();
        midnight.hour = 0;
        assert_eq!(
            format_field("datetime12", None, &ctx(1, Some(midnight))).as_deref(),
            Some("12:04 AM")
        );
        let mut noon = ts();
        noon.hour = 12;
        assert_eq!(
            format_field("datetime13", None, &ctx(1, Some(noon))).as_deref(),
            Some("12:04:05 PM")
        );
    }

    #[test]
    fn datetime_invalid_month_returns_none() {
        let mut t = ts();
        t.month = 0;
        assert!(format_field("datetime1", None, &ctx(1, Some(t))).is_none());
    }

    #[test]
    fn datetime_two_digit_year_handles_negative_modulo() {
        let mut t = ts();
        t.year = 2007;
        assert_eq!(
            format_field("datetime5", None, &ctx(1, Some(t))).as_deref(),
            Some("2-Jan-07")
        );
    }
}

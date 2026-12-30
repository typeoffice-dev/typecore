//! What a locale in a code, `[$-411]`, changes, and the region a chart is drawn in.

use super::calendar::Calendar;
use super::names::Names;
use super::numerals::Numerals;

/// The region of the machine a number is written on, for the forms that follow it and not the code.
///
/// Korea's forms are PowerPoint 16.114 for Mac's on a machine set to Korean (`testing/powerpoint-probes/number-formats` of
/// the `TypeSlides` builder); every other region writes a code as it stands, which is the form of the United States.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Region {
    #[default]
    Other,
    Korea,
    Japan,
    China,
    Taiwan,
}

/// A date or a time that is written as the region does: `[$-F800]`, `[$-F400]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum System {
    Date,
    Time,
}

/// The codes that stand for a form of the region where they are the whole of a format, and Korea's codes for them.
///
/// A slash is written as the region parts a date, a quoted one as it stands.
const OWN_FORMS: [(&str, &str); 8] = [
    ("m/d/yyyy", "yyyy/m/d"),
    ("m/d/yy", "yyyy/m/d"),
    ("m-d-yy", "yyyy\"/\"m\"/\"d"),
    ("m/d/yy h:mm", "yyyy/m/d h:mm"),
    ("d-mmm-yy", "d/mmm/yy"),
    ("d-mmm", "d/mmm"),
    ("mmm-yy", "mmm/yy"),
    ("h:mm AM/PM", "h:mm [$-412]AM/PM"),
];
const OWN_TIME_WITH_SECONDS: (&str, &str) = ("h:mm:ss AM/PM", "h:mm:ss [$-412]AM/PM");

impl Region {
    /// The region of a language tag, `ko-KR`.
    pub fn of(language: Option<&str>) -> Self {
        let tag = language.unwrap_or_default().to_ascii_lowercase();
        let taiwan = ["tw", "hk", "mo", "hant"]
            .iter()
            .any(|part| tag.split('-').any(|own| own == *part));
        match tag.split('-').next() {
            Some("ko") => Self::Korea,
            Some("ja") => Self::Japan,
            Some("zh") if taiwan => Self::Taiwan,
            Some("zh") => Self::China,
            _ => Self::Other,
        }
    }

    /// The code of the whole format `code` in this region: its own form where the code stands for one.
    pub(super) fn code(self, code: &str) -> Option<&'static str> {
        if self != Self::Korea {
            return None;
        }
        let bare = code.replace('\\', "");
        // The two halves of a day stand in capitals, the letters of a date in either.
        let stands_for = |form: &str| {
            bare.eq_ignore_ascii_case(form) && bare.contains("AM/PM") == form.contains("AM/PM")
        };
        OWN_FORMS
            .into_iter()
            .chain([OWN_TIME_WITH_SECONDS])
            .find(|(form, _)| stands_for(form))
            .map(|(_, own)| own)
    }

    /// The code of its long date and of its time.
    pub(super) fn own(self, system: System) -> &'static str {
        match (self, system) {
            (Self::Korea, System::Date) => "[$-412]yyyy\"년\" m\"월\" d\"일\" dddd",
            (Self::Korea, System::Time) => "[$-412]AM/PM h\"시\" m\"분\" s\"초\"",
            (_, System::Date) => "dddd, mmmm d, yyyy",
            (_, System::Time) => "h:mm:ss AM/PM",
        }
    }

    /// What parts the year, the month and the day of a date.
    pub(super) fn date_separator(self) -> &'static str {
        match self {
            Self::Korea => ".",
            _ => "/",
        }
    }

    /// The names `aaa` writes a day of the week by where the code names no language.
    pub(super) fn weekdays(self) -> Names {
        let lcid = match self {
            Self::Korea => 0x412,
            Self::Japan => 0x411,
            Self::China => 0x804,
            Self::Taiwan => 0x404,
            Self::Other => 0x409,
        };
        Names::of_lcid(lcid).unwrap_or(Names::ENGLISH)
    }
}

/// What the part of `[$text-locale]` behind the hyphen says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Locale {
    /// The number of its language, zero where the code states none.
    pub(super) lcid: u16,
    pub(super) names: Option<Names>,
    /// Whether months stand in the form they have beside a day: `[$-FC19]`.
    pub(super) beside_day: bool,
    pub(super) numerals: Numerals,
    pub(super) calendar: Calendar,
    /// Whether the code names a calendar.
    pub(super) states_calendar: bool,
    pub(super) system: Option<System>,
}

/// The locale of `tag`: the hexadecimal number of its language, with its calendar and its numerals in the two bytes above
/// (ECMA-376 Part 1, 18.8.31), or the tag of a language. One that is not known changes nothing but its names, which are
/// English.
pub(super) fn locale(tag: &str) -> Locale {
    if tag.eq_ignore_ascii_case("x-sysdate") {
        return system(System::Date);
    }
    if tag.eq_ignore_ascii_case("x-systime") {
        return system(System::Time);
    }
    if tag.is_empty() {
        return Locale::default();
    }
    let Ok(number) = u32::from_str_radix(tag, 16) else {
        return Locale {
            names: Some(Names::of_tag(tag).unwrap_or(Names::ENGLISH)),
            ..Locale::default()
        };
    };
    let [numerals, calendar, high, low] = number.to_be_bytes();
    let lcid = u16::from_be_bytes([high, low]);
    match lcid {
        0xF800 => return system(System::Date),
        0xF400 => return system(System::Time),
        _ => {}
    }
    let names = (number != 0).then(|| match (calendar, lcid) {
        // The Gregorian calendar in French of the Middle East, and in Arabic.
        (0x09, 0) => Names::of_lcid(0x40C),
        (0x0B, 0) => Names::of_lcid(0xC01),
        _ => Names::of_lcid(lcid),
    });
    Locale {
        lcid,
        names: names.map(|names| names.unwrap_or(Names::ENGLISH)),
        beside_day: high == 0xFC,
        numerals: Numerals::of(numerals),
        calendar: Calendar::of(calendar),
        states_calendar: calendar != 0,
        system: None,
    }
}

fn system(system: System) -> Locale {
    Locale {
        system: Some(system),
        ..Locale::default()
    }
}

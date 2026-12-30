//! The names of months, days and the halves of a day in the languages a code may name.

/// A line a language: its Windows number, its tag, its long and its short months, its long and its short days from
/// Monday, the two halves of a day, and its long months as they stand beside a day where that differs.
///
/// Read from the labels PowerPoint 16.114 for Mac drew with a code of each language
/// (`testing/powerpoint-probes/number-formats` of the `TypeSlides` builder).
const TABLE: &str = include_str!("names.tsv");

/// The bits of a language's number that name the language without its country.
const PRIMARY: u16 = 0x3FF;

/// The bit of the first country of a language.
const FIRST_COUNTRY: u16 = 0x400;

/// The columns of [`TABLE`] behind the number and the tag.
const LONG_MONTHS: usize = 0;
const SHORT_MONTHS: usize = 1;
const LONG_DAYS: usize = 2;
const SHORT_DAYS: usize = 3;
const HALVES: usize = 4;
const MONTHS_BESIDE_DAYS: usize = 5;

/// The names of a language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Names(&'static str);

impl Names {
    /// Those of English in the United States.
    pub const ENGLISH: Self = Self(
        "January|February|March|April|May|June|July|August|September|October|November|December\t\
         Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec\t\
         Monday|Tuesday|Wednesday|Thursday|Friday|Saturday|Sunday\t\
         Mon|Tue|Wed|Thu|Fri|Sat|Sun\tAM|PM",
    );

    /// Those of the language Windows numbers `lcid`: of its country, else of its first one.
    pub fn of_lcid(lcid: u16) -> Option<Self> {
        let first = lcid & PRIMARY | FIRST_COUNTRY;
        by_lcid(lcid).or_else(|| by_lcid(first))
    }

    /// Those of a language by its tag, `de-DE`: of its country, else of the first country of the table.
    pub fn of_tag(tag: &str) -> Option<Self> {
        let language = tag.split('-').next().unwrap_or(tag);
        let exact = lines().find(|line| line.tag.eq_ignore_ascii_case(tag));
        let primary = |line: &Line| {
            let own = line.tag.split('-').next().unwrap_or(line.tag);
            own.eq_ignore_ascii_case(language)
        };
        let line = exact.or_else(|| lines().find(primary))?;
        Some(Self(line.names))
    }

    /// The name of a month from zero, shortened or not.
    pub fn month(self, month: usize, short: bool) -> &'static str {
        self.name(if short { SHORT_MONTHS } else { LONG_MONTHS }, month)
    }

    /// The name a month has beside its day: `марта` of `март`.
    pub fn month_beside_day(self, month: usize) -> &'static str {
        match self.name(MONTHS_BESIDE_DAYS, month) {
            "" => self.month(month, false),
            name => name,
        }
    }

    /// The name of a day of the week from Monday, shortened or not.
    pub fn weekday(self, day: usize, short: bool) -> &'static str {
        self.name(if short { SHORT_DAYS } else { LONG_DAYS }, day)
    }

    /// The word for the hours before noon or after it.
    pub fn half(self, after_noon: bool) -> &'static str {
        self.name(HALVES, usize::from(after_noon))
    }

    fn name(self, column: usize, at: usize) -> &'static str {
        let column = self.0.split('\t').nth(column).unwrap_or_default();
        column.split('|').nth(at).unwrap_or_default()
    }
}

struct Line {
    lcid: &'static str,
    tag: &'static str,
    names: &'static str,
}

fn lines() -> impl Iterator<Item = Line> {
    TABLE.lines().filter_map(|line| {
        let (lcid, line) = line.split_once('\t')?;
        let (tag, names) = line.split_once('\t')?;
        Some(Line { lcid, tag, names })
    })
}

fn by_lcid(lcid: u16) -> Option<Names> {
    let known = |line: &Line| u16::from_str_radix(line.lcid, 16) == Ok(lcid);
    lines().find(known).map(|line| Names(line.names))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_has_all_its_names() {
        for line in lines() {
            let counts: Vec<usize> = line
                .names
                .split('\t')
                .map(|column| column.split('|').filter(|name| !name.is_empty()).count())
                .collect();
            let whole = [12, 12, 7, 7, 2];
            assert_eq!(counts[..5], whole, "{}", line.tag);
            assert!(matches!(counts[5..], [] | [12]), "{}", line.tag);
            assert!(u16::from_str_radix(line.lcid, 16).is_ok(), "{}", line.tag);
        }
        assert_eq!(by_lcid(0x409), Some(Names::ENGLISH));
    }

    #[test]
    fn a_language_is_found_by_its_country_else_by_its_first_one() {
        let january = |names: Option<Names>| names.map(|names| names.month(0, false));
        assert_eq!(january(Names::of_lcid(0x0C07)), Some("Jänner"));
        assert_eq!(january(Names::of_lcid(0x0007)), Some("Januar"));
        assert_eq!(january(Names::of_lcid(0x1007)), Some("Januar"));
        assert_eq!(january(Names::of_lcid(0x0ABC)), None);
        assert_eq!(january(Names::of_tag("de-AT")), Some("Jänner"));
        assert_eq!(january(Names::of_tag("de")), Some("Januar"));
        assert_eq!(january(Names::of_tag("x-euro")), None);
        let russian = Names::of_lcid(0x419).unwrap();
        assert_eq!(russian.month(2, false), "март");
        assert_eq!(russian.month_beside_day(2), "марта");
        assert_eq!(Names::ENGLISH.month_beside_day(2), "March");
    }
}

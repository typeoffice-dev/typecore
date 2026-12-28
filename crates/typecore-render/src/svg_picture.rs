//! An SVG picture's source as `PowerPoint` draws it, where the file says more than `PowerPoint`
//! reads or less than a reader of SVG asks for.
//!
//! `PowerPoint` ignores the focal radius `fr` of a `<radialGradient>`: the
//! gradient is drawn as an SVG 1.1 one, whose focal point is a point. Measured
//! in `PowerPoint` 16 by saving a document as PDF and reading the embedded raster
//! of a picture whose SVG paints `cx="200" cy="150" r="40" fx="224" fy="150"
//! fr="10" spreadMethod="repeat"` on a 400 by 300 box: the rings along the
//! focal row sit at 224, 240, 256 and so on to the right and at 160, 96 and
//! 32 to the left. That is a circle of radius `40 * k` centred on
//! `224 - 24 * k`, where honouring `fr` would give a radius of `10 + 30 * k`
//! and a spacing of 6 and 54. The same gradient with `fr="0"` draws the same
//! rings, so `fr` is not read at all.
//!
//! The picture's intrinsic size, which the display list names its pixels in and the document is
//! stretched from, is what the root's `width` and `height` state. A side with no length of its own
//! (none, a percentage, 0, less than 0) is the `viewBox`'s, in its proportion to the other side
//! where that one has a length. Without a `viewBox` it is 500 px, or the percentage of them the
//! root states. An `em` is the root's own `font-size`, 12 px where it states none, and an `ex` half
//! of it; a `width` or a `height` in the root's `style` is not read. A root `<svg>` with no namespace
//! is drawn as one of SVG's. A file in ISO-8859-1 is drawn, whether it says so or not, and one in
//! UTF-16 is not (`PowerPoint` 16.114, `testing/powerpoint-probes/svg-roots` of the presentation's
//! repository).
//!
//! Writing all of that into the source states it once for every consumer: the SVG, the PNG and the
//! PDF draw the same document at the same size.

use std::borrow::Cow;
use std::ops::Range;
use std::str;

/// The side of a document whose root states neither a length nor a `viewBox`, in px.
const UNSTATED_SIDE: f64 = 500.0;

/// The font size of a root that states none, in px.
const FONT_SIZE: f64 = 12.0;

const NAMESPACE: &str = "http://www.w3.org/2000/svg";

/// What `PowerPoint` 16.114 makes of the file of an SVG picture.
#[derive(Clone, Debug, PartialEq)]
pub enum SvgFile<'s> {
    /// A document, as it is drawn, and its intrinsic size in whole px, at least one each way.
    Document {
        source: Cow<'s, [u8]>,
        size: (u32, u32),
    },
    /// A document of another root, of which nothing is drawn.
    Other,
    /// No markup with a root element, or another document that does not end: the box of a picture
    /// that cannot be shown.
    Unread,
}

impl<'s> SvgFile<'s> {
    /// The file `svg`, read as far as its root and its gradients: whether the rest is markup
    /// shows when it is drawn.
    #[must_use]
    pub fn read(svg: &'s [u8]) -> Self {
        match text(svg) {
            Some(Cow::Borrowed(text)) => Self::of(text),
            Some(Cow::Owned(text)) => SvgFile::of(&text).owned(),
            None => Self::Unread,
        }
    }

    /// The same without what it borrows.
    fn owned<'o>(self) -> SvgFile<'o> {
        match self {
            Self::Document { source, size } => SvgFile::Document {
                source: Cow::Owned(source.into_owned()),
                size,
            },
            Self::Other => SvgFile::Other,
            Self::Unread => SvgFile::Unread,
        }
    }

    /// The file whose characters are those of `svg`, in UTF-8.
    fn of(svg: &'s [u8]) -> Self {
        let Some(root) = root(svg) else {
            return Self::Unread;
        };
        let attrs = attributes(svg, root.attrs.clone());
        let name = &svg[root.name.clone()];
        let namespace = namespace(name, &attrs);
        if local(name) != b"svg" || namespace.is_some_and(|stated| stated != NAMESPACE.as_bytes()) {
            return if ends(svg, &root) {
                Self::Other
            } else {
                Self::Unread
            };
        }
        let size = RootSize::of(&attrs);
        let mut drawn = Rewritten::of(svg);
        let named = root.name.end..root.name.end;
        // A prefix that is not declared is no markup, which shows when the document is drawn.
        let bare = namespace.is_none() && name == b"svg";
        if bare {
            drawn.replace(named.clone(), format!(" xmlns=\"{NAMESPACE}\"").as_bytes());
        }
        if !size.stated {
            let sides = format!(" width=\"{}\" height=\"{}\"", size.width, size.height);
            drawn.replace(named, sides.as_bytes());
        }
        for attr in &attrs {
            let rewritten = match attr.name {
                b"xmlns" => bare,
                b"width" | b"height" => !size.stated,
                _ => false,
            };
            if rewritten {
                drawn.replace(attr.range.clone(), b"");
            }
        }
        let mut at = root.attrs.end;
        while let Some(tag) = start_tag(svg, at) {
            at = tag.attrs.end;
            if local(&svg[tag.name.clone()]) == b"radialGradient" {
                let attrs = attributes(svg, tag.attrs);
                for radius in attrs.iter().filter(|a| a.name == b"fr") {
                    drawn.replace(radius.range.clone(), b"");
                }
            }
        }
        Self::Document {
            source: drawn.done(),
            size: (whole(size.width), whole(size.height)),
        }
    }
}

/// The characters of the file `svg` in UTF-8, where they are those of a document in XML: a file
/// that says it is in ISO-8859-1 is read as that, and what is no UTF-8 in any other is no character.
/// `None` for one that holds a character no document may (XML 1.0, 2.2), which one in UTF-16 or a
/// packed one does.
fn text(svg: &[u8]) -> Option<Cow<'_, [u8]>> {
    let kept = |b: &u8| *b >= b' ' || matches!(b, b'\t' | b'\n' | b'\r');
    if !svg.iter().all(kept) {
        return None;
    }
    let declared = declaration(svg);
    let latin = declared.clone().is_some_and(|declared| {
        let attrs = attributes(svg, declared.start + 5..declared.end - 2);
        let mut encodings = attrs.iter().filter(|a| a.name == b"encoding");
        encodings.any(|a| a.value.eq_ignore_ascii_case(b"ISO-8859-1"))
    });
    if svg.is_ascii() || !latin && str::from_utf8(svg).is_ok() {
        return Some(Cow::Borrowed(svg));
    }
    // The declaration names the encoding the file was in.
    let rest = &svg[declared.map_or(0, |declared| declared.end)..];
    let read = if latin {
        rest.iter().copied().map(char::from).collect()
    } else {
        String::from_utf8_lossy(rest).into_owned()
    };
    Some(Cow::Owned(read.into_bytes()))
}

/// Where the XML declaration of `svg` stands, from its `<?xml` to its `?>`.
fn declaration(svg: &[u8]) -> Option<Range<usize>> {
    let from = if svg.starts_with("\u{feff}".as_bytes()) {
        3
    } else {
        0
    };
    svg[from..]
        .starts_with(b"<?xml")
        .then(|| find(svg, from + 5, b"?>"))?
        .map(|end| from..end + 2)
}

/// The namespace a root called `name` states for itself; `None` where it states none.
fn namespace<'s>(name: &[u8], attrs: &[Attribute<'s>]) -> Option<&'s [u8]> {
    let prefix = name.len() - local(name).len();
    let stated = attrs.iter().find(|a| match prefix {
        0 => a.name == b"xmlns",
        _ => a.name.strip_prefix(b"xmlns:") == Some(&name[..prefix - 1]),
    })?;
    (!stated.value.is_empty()).then_some(stated.value)
}

/// Whether the document whose root is `root` goes on to its root's end.
fn ends(svg: &[u8], root: &Tag) -> bool {
    let empty = svg[root.attrs.clone()].last() == Some(&b'/');
    let closed = || {
        let last = svg.trim_ascii_end().strip_suffix(b">")?;
        let last = last
            .trim_ascii_end()
            .strip_suffix(&svg[root.name.clone()])?;
        last.strip_suffix(b"</")
    };
    empty || closed().is_some()
}

/// A source with parts of it replaced, in the order they stand in.
struct Rewritten<'s> {
    source: &'s [u8],
    out: Vec<u8>,
    /// How much of `source` is in `out`.
    copied: usize,
}

impl<'s> Rewritten<'s> {
    fn of(source: &'s [u8]) -> Self {
        Self {
            source,
            out: Vec::new(),
            copied: 0,
        }
    }

    fn replace(&mut self, part: Range<usize>, with: &[u8]) {
        self.out
            .extend_from_slice(&self.source[self.copied..part.start]);
        self.out.extend_from_slice(with);
        self.copied = part.end;
    }

    /// The source itself where nothing was replaced.
    fn done(mut self) -> Cow<'s, [u8]> {
        if self.out.is_empty() && self.copied == 0 {
            return Cow::Borrowed(self.source);
        }
        self.out.extend_from_slice(&self.source[self.copied..]);
        Cow::Owned(self.out)
    }
}

/// A start tag: where its name stands and where its attributes, up to its `>`.
struct Tag {
    name: Range<usize>,
    attrs: Range<usize>,
}

/// The root's start tag; `None` where the file holds no whole one.
fn root(svg: &[u8]) -> Option<Tag> {
    start_tag(svg, 0).filter(|tag| tag.attrs.end < svg.len())
}

/// The first start tag from `at`, past comments, instructions, end tags and the declarations of a
/// document type. One that never closes ends with the file.
fn start_tag(svg: &[u8], mut at: usize) -> Option<Tag> {
    loop {
        let open = at + svg.get(at..)?.iter().position(|b| *b == b'<')?;
        let rest = &svg[open..];
        at = if rest.starts_with(b"<!--") {
            find(svg, open + 4, b"-->")? + 3
        } else if rest.starts_with(b"<![CDATA[") {
            find(svg, open + 9, b"]]>")? + 3
        } else if rest.starts_with(b"<?") {
            find(svg, open + 2, b"?>")? + 2
        } else if rest.starts_with(b"<!") {
            // The declarations inside a document type's brackets are read one by one.
            unquoted(svg, open + 2, |b| matches!(b, b'>' | b'[')) + 1
        } else if rest.starts_with(b"</") {
            open + 2
        } else {
            let from = open + 1;
            let name = svg[from..]
                .iter()
                .position(|b| b.is_ascii_whitespace() || matches!(b, b'>' | b'/'));
            let end = name.map_or(svg.len(), |len| from + len);
            return Some(Tag {
                name: from..end,
                attrs: end..unquoted(svg, end, |b| b == b'>'),
            });
        };
    }
}

/// A name without its prefix.
fn local(name: &[u8]) -> &[u8] {
    name.rsplit(|b| *b == b':').next().unwrap_or(name)
}

fn find(haystack: &[u8], from: usize, needle: &[u8]) -> Option<usize> {
    haystack
        .get(from..)?
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|p| from + p)
}

/// The index of the first byte from `from` on that `ends` and stands in no quoted value; the end of
/// `svg` where there is none.
fn unquoted(svg: &[u8], from: usize, ends: impl Fn(u8) -> bool) -> usize {
    let mut quote: Option<u8> = None;
    for (i, b) in svg.iter().enumerate().skip(from) {
        match quote {
            Some(q) if *b == q => quote = None,
            Some(_) => {}
            None if ends(*b) => return i,
            None if matches!(b, b'"' | b'\'') => quote = Some(*b),
            None => {}
        }
    }
    svg.len()
}

/// An attribute of a start tag.
struct Attribute<'s> {
    name: &'s [u8],
    /// Its value without the quotes; empty where it has none.
    value: &'s [u8],
    /// Where it stands, with the whitespace before it.
    range: Range<usize>,
}

/// The attributes that stand in `part` of `svg`, those of one start tag.
fn attributes(svg: &[u8], part: Range<usize>) -> Vec<Attribute<'_>> {
    let end = part.end;
    let past = |mut at: usize, over: &dyn Fn(u8) -> bool| {
        while at < end && over(svg[at]) {
            at += 1;
        }
        at
    };
    let space = |b: u8| b.is_ascii_whitespace();
    let mut found = Vec::new();
    let mut at = part.start;
    loop {
        let from = at;
        let name_from = past(at, &space);
        if name_from >= end || svg[name_from] == b'/' {
            return found;
        }
        let name_end = past(name_from, &|b| !space(b) && !matches!(b, b'=' | b'/'));
        let mut value = name_end..name_end;
        at = past(name_end, &space);
        if at < end && svg[at] == b'=' {
            at = past(at + 1, &space);
            match svg[at..end].first() {
                Some(quote @ (b'"' | b'\'')) => {
                    value = at + 1..past(at + 1, &|b| b != *quote);
                    at = (value.end + 1).min(end);
                }
                _ => {
                    value = at..past(at, &|b| !space(b));
                    at = value.end;
                }
            }
        }
        if name_end == name_from {
            // A byte that starts no attribute: step over it.
            at = at.max(name_from + 1);
            continue;
        }
        found.push(Attribute {
            name: &svg[name_from..name_end],
            value: &svg[value],
            range: from..at,
        });
    }
}

/// Px in one unit of an SVG length that says how long it is, by the unit's name; a bare number is
/// in px.
const UNITS: [(&str, f64); 7] = [
    ("px", 1.0),
    ("pt", 96.0 / 72.0),
    ("pc", 16.0),
    ("in", 96.0),
    ("cm", 96.0 / 2.54),
    ("mm", 96.0 / 25.4),
    ("", 1.0),
];

/// An SVG length (`120`, `3cm`).
#[derive(Clone, Copy)]
enum Length {
    Px(f64),
    /// In the font size of its element.
    Em(f64),
    /// As a share of a side it is not told here.
    Share(f64),
}

impl Length {
    /// `None` for an unknown unit or a length of no size.
    fn read(value: &str) -> Option<Self> {
        let value = value.trim();
        let more = |number: &str| {
            let number = number.trim_end().parse::<f64>().ok()?;
            (number.is_finite() && number > 0.0).then_some(number)
        };
        if let Some(number) = value.strip_suffix('%') {
            return Some(Self::Share(more(number)? / 100.0));
        }
        if let Some(number) = value.strip_suffix("em") {
            return more(number).map(Self::Em);
        }
        if let Some(number) = value.strip_suffix("ex") {
            return Some(Self::Em(more(number)? / 2.0));
        }
        let (number, px) = UNITS
            .iter()
            .find_map(|(unit, px)| Some((value.strip_suffix(unit)?, px)))?;
        Some(Self::Px(more(number)? * px))
    }

    /// The length in px where the font size is `em`; `None` for a share.
    fn px(self, em: f64) -> Option<f64> {
        match self {
            Self::Px(px) => Some(px),
            Self::Em(times) => Some(times * em),
            Self::Share(_) => None,
        }
    }
}

/// The intrinsic size of a document, in px.
struct RootSize {
    width: f64,
    height: f64,
    /// Whether the root's own `width` and `height` say so in units that need nothing else.
    stated: bool,
}

impl RootSize {
    fn of(attrs: &[Attribute<'_>]) -> Self {
        let value = |name: &[u8]| {
            let attribute = attrs.iter().find(|a| a.name == name)?;
            str::from_utf8(attribute.value).ok()
        };
        let view_box = value(b"viewBox").and_then(|v| {
            let n: Vec<f64> = v
                .split(|c: char| c.is_whitespace() || c == ',')
                .filter(|s| !s.is_empty())
                .take(5)
                .filter_map(|s| s.parse().ok())
                .collect();
            match n.as_slice() {
                [_, _, w, h] if w.is_normal() && h.is_normal() && *w > 0.0 && *h > 0.0 => {
                    Some((*w, *h))
                }
                _ => None,
            }
        });
        let length = |name: &[u8]| value(name).and_then(Length::read);
        let em = length(b"font-size")
            .and_then(|size| size.px(FONT_SIZE))
            .unwrap_or(FONT_SIZE);
        let sides = (length(b"width"), length(b"height"));
        let px = |side: Option<Length>| side.and_then(|side| side.px(em));
        let unstated = |side: Option<Length>| match side {
            Some(Length::Share(share)) => UNSTATED_SIDE * share,
            _ => px(side).unwrap_or(UNSTATED_SIDE),
        };
        let (width, height) = match ((px(sides.0), px(sides.1)), view_box) {
            ((Some(w), Some(h)), _) => (w, h),
            ((Some(w), None), Some((vw, vh))) => (w, w * vh / vw),
            ((None, Some(h)), Some((vw, vh))) => (h * vw / vh, h),
            ((None, None), Some(size)) => size,
            (_, None) => (unstated(sides.0), unstated(sides.1)),
        };
        Self {
            width,
            height,
            stated: matches!(sides, (Some(Length::Px(_)), Some(Length::Px(_)))),
        }
    }
}

/// A side in whole px, at least one.
fn whole(side: f64) -> u32 {
    let side = side.round().clamp(1.0, f64::from(u32::MAX));
    // Clamped to the range of u32 above.
    side as u32
}

#[cfg(test)]
mod tests {
    use typecore_draw::Rect;
    use typecore_image::{SvgFonts, read_svg};

    use super::*;
    use crate::effects::items_bbox;

    /// A root that says all a reader asks for.
    const ROOT: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="3">"#;

    fn document(svg: &str) -> (String, (u32, u32)) {
        match SvgFile::read(svg.as_bytes()) {
            SvgFile::Document { source, size } => {
                (String::from_utf8(source.into_owned()).expect("UTF-8"), size)
            }
            other => panic!("{other:?}: {svg}"),
        }
    }

    /// `inside` as it is drawn in a document that is drawn as it stands.
    fn drawn(inside: &str) -> String {
        let (source, _) = document(&format!("{ROOT}{inside}</svg>"));
        let inside = source.strip_prefix(ROOT).expect("the root");
        inside.strip_suffix("</svg>").expect("its end").to_owned()
    }

    #[test]
    fn the_focal_radius_of_a_radial_gradient_is_dropped() {
        let svg = r##"<defs><radialGradient id="g" cx="200" cy="150" r="40" fx="224" fy="150" fr="10" spreadMethod="repeat"><stop offset="0" stop-color="#d81b60"/></radialGradient></defs>"##;
        let out = drawn(svg);
        assert!(!out.contains("fr="), "{out}");
        assert_eq!(out, svg.replace(r#" fr="10""#, ""));
    }

    #[test]
    fn a_zero_focal_radius_and_a_quote_style_are_dropped_alike() {
        let out = drawn("<radialGradient fr='0' r='5'/><svg:radialGradient\n fr = \"3\" r=\"5\"/>");
        assert_eq!(out, "<radialGradient r='5'/><svg:radialGradient r=\"5\"/>");
    }

    #[test]
    fn only_a_radial_gradient_loses_it() {
        let svg = format!(
            r#"{ROOT}<linearGradient fr="2"/><circle fr="3" r="4"/><radialGradient frx="5" xfr="6" r="7" data="fr=1 >"/></svg>"#
        );
        let SvgFile::Document { source, .. } = SvgFile::read(svg.as_bytes()) else {
            panic!("a document");
        };
        assert!(matches!(source, Cow::Borrowed(_)));
    }

    #[test]
    fn a_gradient_in_a_comment_is_left_alone() {
        let svg = r#"<!-- <radialGradient fr="1"/> --><radialGradient fr="2" r="1"/>"#;
        assert_eq!(
            drawn(svg),
            r#"<!-- <radialGradient fr="1"/> --><radialGradient r="1"/>"#
        );
    }

    #[test]
    fn every_gradient_in_the_file_is_read() {
        let svg = r#"<radialGradient fr="1" id="a"/><rect/><radialGradient id="b" fr="2"/>"#;
        assert_eq!(
            drawn(svg),
            r#"<radialGradient id="a"/><rect/><radialGradient id="b"/>"#
        );
    }

    /// Each root with the sides it is drawn at, which are written into the source where the root
    /// does not state both.
    #[test]
    fn the_size_is_the_root_s_or_its_view_box_s_or_five_hundred() {
        let read = |attrs: &str| {
            let (source, size) = document(&format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" {attrs}/>"#
            ));
            let file = SvgFile::read(source.as_bytes());
            let SvgFile::Document { source, size: same } = file else {
                panic!("{source}");
            };
            // The source written states its size itself.
            assert!(matches!(source, Cow::Borrowed(_)), "{attrs}");
            assert_eq!(same, size, "{attrs}");
            size
        };
        for (attrs, size) in [
            (r#"width="400" height="300""#, (400, 300)),
            (r#"width="1in" height="72pt""#, (96, 96)),
            (r#"width="25em" height="20em""#, (300, 240)),
            (r#"width="50ex" height="40ex""#, (300, 240)),
            (r#"width="25em" height="20em" font-size="20""#, (500, 400)),
            (r#"style="width:400px;height:300px""#, (500, 500)),
            (r#"width="400" height="300" viewBox="0 0 8 3""#, (400, 300)),
            (r#"viewBox="0 0 800 300""#, (800, 300)),
            // A percentage and nothing are no length of the root's own.
            (
                r#"width="100%" height="100%" viewBox="0 0 800 300""#,
                (800, 300),
            ),
            (
                r#"width="50%" height="50%" viewBox="0 0 800 300""#,
                (800, 300),
            ),
            (r#"width="0" height="0" viewBox="0 0 800 300""#, (800, 300)),
            // One side and the box's proportion give the other.
            (r#"width="400" viewBox="0,0,800,600""#, (400, 300)),
            (r#"height="300" viewBox="0 0 800 600""#, (400, 300)),
            (r#"width="400""#, (400, 500)),
            (r#"height="300""#, (500, 300)),
            (r#"width="400" height="100%""#, (400, 500)),
            (r#"width="50%" height="50%""#, (250, 250)),
            (r#"width="0" height="0""#, (500, 500)),
            (r#"width="-400" height="300""#, (500, 300)),
            (r#"viewBox="0 0 0 300""#, (500, 500)),
            ("", (500, 500)),
            // A value that quotes another attribute is not that attribute.
            (
                r#"data-x=" width='9' " svg:width="1" height="300""#,
                (500, 300),
            ),
        ] {
            assert_eq!(read(attrs), size, "{attrs}");
        }
    }

    /// What is seen of a box of 400 by 300 px and of a circle of radius 90 px at (200, 150) in
    /// PowerPoint 16.114's own pictures of these roots: the left, top, right and bottom edge of
    /// each as shares of the picture, as `testing/powerpoint-probes/svg-roots` reads them at 144
    /// dpi. What passes the document's edge is cut there.
    #[test]
    fn a_document_is_drawn_where_powerpoint_draws_it() {
        let seen = |attrs: &str, shape: &str| {
            let (source, (width, height)) = document(&format!("<svg {attrs}>{shape}</svg>"));
            let (width, height) = (f64::from(width), f64::from(height));
            let read = read_svg(source.as_bytes(), width, height, &SvgFonts::new(&[]));
            let whole = items_bbox(&read.expect("an SVG").list.items).expect("a shape");
            [
                whole.x.max(0.0) / width,
                whole.y.max(0.0) / height,
                whole.right().min(width) / width,
                whole.bottom().min(height) / height,
            ]
        };
        let rows: &[(&str, [f64; 4], [f64; 4])] = &[
            (
                r#"width="400" height="300""#,
                [0.0, 0.0, 1.002, 1.0],
                [0.275, 0.2, 0.725, 0.8],
            ),
            ("", [0.0, 0.0, 0.802, 0.6], [0.22, 0.12, 0.58, 0.48]),
            (
                r#"width="400""#,
                [0.0, 0.0, 1.002, 0.6],
                [0.275, 0.12, 0.725, 0.48],
            ),
            (
                r#"height="300""#,
                [0.0, 0.0, 0.802, 1.0],
                [0.22, 0.2, 0.58, 0.8],
            ),
            (
                r#"width="100%" height="100%""#,
                [0.0, 0.0, 0.802, 0.6],
                [0.22, 0.12, 0.58, 0.48],
            ),
            (
                r#"width="50%" height="50%""#,
                [0.0, 0.0, 1.002, 1.002],
                [0.442, 0.24, 1.002, 0.962],
            ),
            (
                r#"width="400" height="100%""#,
                [0.0, 0.0, 1.002, 0.6],
                [0.275, 0.12, 0.725, 0.48],
            ),
            (
                r#"width="0" height="0""#,
                [0.0, 0.0, 0.802, 0.6],
                [0.22, 0.12, 0.58, 0.48],
            ),
            (
                r#"width="-400" height="300""#,
                [0.0, 0.0, 0.802, 1.0],
                [0.22, 0.2, 0.58, 0.8],
            ),
            (
                r#"viewBox="0 0 800 300""#,
                [0.0, 0.0, 0.5, 1.0],
                [0.138, 0.2, 0.362, 0.8],
            ),
            (
                r#"width="100%" height="100%" viewBox="0 0 800 300""#,
                [0.0, 0.0, 0.5, 1.0],
                [0.138, 0.2, 0.362, 0.8],
            ),
            (
                r#"width="50%" height="50%" viewBox="0 0 800 300""#,
                [0.0, 0.0, 0.5, 1.0],
                [0.138, 0.2, 0.362, 0.8],
            ),
            (
                r#"width="0" height="0" viewBox="0 0 800 300""#,
                [0.0, 0.0, 0.5, 1.0],
                [0.138, 0.2, 0.362, 0.8],
            ),
            (
                r#"width="400" viewBox="0 0 800 600""#,
                [0.0, 0.0, 0.5, 0.5],
                [0.138, 0.1, 0.362, 0.4],
            ),
            (
                r#"height="300" viewBox="0 0 800 300""#,
                [0.0, 0.0, 0.5, 1.0],
                [0.138, 0.2, 0.362, 0.8],
            ),
            (
                r#"width="25em" height="20em""#,
                [0.0, 0.0, 1.002, 1.002],
                [0.367, 0.251, 0.968, 1.0],
            ),
            (
                r#"width="25em" height="20em" font-size="20""#,
                [0.0, 0.0, 0.802, 0.751],
                [0.22, 0.149, 0.58, 0.6],
            ),
            (
                r#"width="50ex" height="40ex""#,
                [0.0, 0.0, 1.002, 1.002],
                [0.367, 0.251, 0.968, 1.0],
            ),
            (
                r#"style="width:400px;height:300px""#,
                [0.0, 0.0, 0.802, 0.6],
                [0.22, 0.12, 0.58, 0.48],
            ),
        ];
        for (attrs, green, yellow) in rows {
            for (shape, measured) in [
                (r#"<rect width="400" height="300"/>"#, green),
                (r#"<circle cx="200" cy="150" r="90"/>"#, yellow),
            ] {
                let drawn = seen(attrs, shape);
                // A reading tells an edge to a pixel, of which the picture has 600 by 450.
                let near = drawn
                    .iter()
                    .zip(measured)
                    .all(|(d, m)| (d - m).abs() < 0.004);
                assert!(near, "{attrs}: {shape} at {drawn:?}, measured {measured:?}");
            }
        }
    }

    /// A prefix is what the file declares it to be: SVG's own draws, and one it does not declare
    /// makes the file no markup.
    #[test]
    fn a_prefix_draws_where_it_is_declared() {
        let fonts = SvgFonts::new(&[]);
        let reads = |svg: &str| read_svg(document(svg).0.as_bytes(), 4.0, 3.0, &fonts);
        let prefixed = r#"<s:svg xmlns:s="http://www.w3.org/2000/svg" width="4" height="3"><s:rect width="4" height="3"/></s:svg>"#;
        let bounds = reads(prefixed).ok().and_then(|r| items_bbox(&r.list.items));
        assert_eq!(bounds, Some(Rect::new(0.0, 0.0, 4.0, 3.0)));
        for undeclared in [
            &format!(r##"{ROOT}<use xlink:href="#a"/></svg>"##),
            r#"<s:svg width="4" height="3"/>"#,
        ] {
            assert!(reads(undeclared).is_err(), "{undeclared}");
        }
    }

    #[test]
    fn a_side_the_root_does_not_state_is_written_in_its_place() {
        let (source, _) = document(
            r#"<svg width="100%" xmlns="http://www.w3.org/2000/svg" height = '20' viewBox="0 0 30 40"><rect width="1" height="2"/></svg>"#,
        );
        assert_eq!(
            source,
            r#"<svg width="15" height="20" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 30 40"><rect width="1" height="2"/></svg>"#
        );
    }

    #[test]
    fn a_root_with_no_namespace_is_given_the_one_of_svg() {
        let (source, size) = document(r#"<svg width="4" height="3"><g/></svg>"#);
        assert_eq!(source, format!("{ROOT}<g/></svg>"));
        assert_eq!(size, (4, 3));
        let (source, _) = document(r#"<svg width="4" height="3" xmlns=""><g/></svg>"#);
        assert_eq!(source, format!("{ROOT}<g/></svg>"));
        // One that names SVG's by a prefix keeps it, and one of another is no picture.
        let prefixed = r#"<s:svg xmlns:s="http://www.w3.org/2000/svg" width="4" height="3"/>"#;
        assert_eq!(document(prefixed).0, prefixed);
        for other in [
            r#"<svg xmlns="http://example.org/other" width="4" height="3"/>"#,
            r#"<s:svg xmlns="http://www.w3.org/2000/svg" xmlns:s="urn:other"></s:svg >"#,
        ] {
            assert_eq!(SvgFile::read(other.as_bytes()), SvgFile::Other, "{other}");
        }
    }

    #[test]
    fn the_root_is_found_past_what_stands_before_it() {
        for before in [
            "\u{feff}",
            "<?xml version=\"1.0\"?>\n",
            "<!-- <svg width=\"9\" height=\"9\"> it's > -->",
            "<!DOCTYPE svg PUBLIC \"-//W3C//DTD SVG 1.1//EN\" \"svg11.dtd\">",
            "<!DOCTYPE svg [<!-- it's --><!ENTITY a \"<svg width='9'>\"><!ENTITY b 'x>']>",
        ] {
            let svg = format!("{before}{ROOT}</svg>");
            assert_eq!(document(&svg), (svg.clone(), (4, 3)), "{before}");
        }
    }

    /// A file that is not in UTF-8 is drawn from its characters, which are written in it.
    #[test]
    fn the_characters_of_a_file_in_another_encoding_are_read() {
        let inside = "<title>caf\u{e9}</title></svg>";
        let latin = |text: &str| -> Vec<u8> { text.chars().map(|c| c as u8).collect() };
        let read = |file: &[u8]| match SvgFile::read(file) {
            SvgFile::Document { source, .. } => String::from_utf8(source.into_owned()),
            other => panic!("{other:?}"),
        };
        let says = |encoding: &str| format!("<?xml version='1.0' encoding='{encoding}'?>");
        let said = format!("{}{ROOT}{inside}", says("iso-8859-1"));
        assert_eq!(read(&latin(&said)), Ok(format!("{ROOT}{inside}")));
        // One that does not say so loses the characters that are none in UTF-8.
        let lost = format!("{ROOT}{}", inside.replace('\u{e9}', "\u{fffd}"));
        let unsaid = format!("{ROOT}{inside}");
        assert_eq!(read(&latin(&unsaid)), Ok(lost.clone()));
        let wrong = format!("{}{unsaid}", says("UTF-8"));
        assert_eq!(read(&latin(&wrong)), Ok(lost));
        // One in UTF-8 stands as it is, its declaration with it.
        for before in ["", "\u{feff}", &says("UTF-8")] {
            let file = format!("{before}{unsaid}");
            assert_eq!(read(file.as_bytes()), Ok(file));
        }
        // An instruction that never ends is no declaration and leads to no root.
        assert_eq!(SvgFile::read(b"<?xml encoding='\xe9'"), SvgFile::Unread);
    }

    #[test]
    fn a_file_with_no_root_is_unread_and_another_document_is_no_picture() {
        for unread in [
            &b""[..],
            b"not a picture",
            b"<!-- a comment",
            b"<svg width=\"4\" height=\"3",
            b"\x1f\x8b\x08\x00\x00",
            b"\xff\xfe<\0s\0v\0g\0>\0",
            b"<html><body><svg/></body",
            b"<html><body><svg/></body>",
        ] {
            assert_eq!(SvgFile::read(unread), SvgFile::Unread, "{unread:?}");
        }
        for other in ["<html><svg/></html>", "<note><to>x</to></note>", "<html/>"] {
            assert_eq!(SvgFile::read(other.as_bytes()), SvgFile::Other, "{other}");
        }
    }
}

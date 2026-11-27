//! An SVG picture's source as `PowerPoint` draws it, where the file says
//! more than `PowerPoint` reads.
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
//! Dropping the attribute from the source states that once for every
//! consumer: the SVG, the PNG and the PDF all draw the rings `PowerPoint`
//! does.
//!
//! The picture's intrinsic size, which the display list names its pixels
//! in, is read from the root element's `width` and `height`, or its
//! `viewBox` where it states none ([`svg_size`]).

use std::borrow::Cow;
use std::str;

/// `svg` with the `fr` attribute removed from every `<radialGradient>`
/// start tag, and the bytes themselves when there is none to remove.
pub fn as_powerpoint_draws(svg: &[u8]) -> Cow<'_, [u8]> {
    let mut out: Option<Vec<u8>> = None;
    let mut copied = 0;
    let mut at = 0;
    while let Some(offset) = svg[at..].iter().position(|b| *b == b'<') {
        let open = at + offset;
        at = open + 1;
        if svg[open..].starts_with(b"<!--") {
            at = find(svg, open + 4, b"-->").map_or(svg.len(), |end| end + 3);
            continue;
        }
        let name_start = open + 1;
        let name_end = name_start
            + svg[name_start..]
                .iter()
                .position(|b| b.is_ascii_whitespace() || matches!(b, b'>' | b'/'))
                .unwrap_or(svg.len() - name_start);
        let name = &svg[name_start..name_end];
        let local = name.rsplit(|b| *b == b':').next().unwrap_or(name);
        if local != b"radialGradient" {
            continue;
        }
        let tag_end = tag_end(svg, name_end);
        let removals = fr_attributes(&svg[name_end..tag_end]);
        if removals.is_empty() {
            at = tag_end;
            continue;
        }
        let buffer = out.get_or_insert_with(|| Vec::with_capacity(svg.len()));
        for (from, to) in removals {
            buffer.extend_from_slice(&svg[copied..name_end + from]);
            copied = name_end + to;
        }
        at = tag_end;
    }
    match out {
        Some(mut buffer) => {
            buffer.extend_from_slice(&svg[copied..]);
            Cow::Owned(buffer)
        }
        None => Cow::Borrowed(svg),
    }
}

fn find(haystack: &[u8], from: usize, needle: &[u8]) -> Option<usize> {
    haystack
        .get(from..)?
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|p| from + p)
}

/// The index of the `>` that closes the start tag whose attributes begin at
/// `from`, skipping quoted values; the end of `svg` when it never closes.
fn tag_end(svg: &[u8], from: usize) -> usize {
    let mut quote: Option<u8> = None;
    for (i, b) in svg.iter().enumerate().skip(from) {
        match quote {
            Some(q) if *b == q => quote = None,
            Some(_) => {}
            None if *b == b'"' || *b == b'\'' => quote = Some(*b),
            None if *b == b'>' => return i,
            None => {}
        }
    }
    svg.len()
}

/// The byte ranges, within a start tag's attributes, of each `fr`
/// attribute with the whitespace before it.
fn fr_attributes(attrs: &[u8]) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut i = 0;
    while i < attrs.len() {
        let space_from = i;
        while i < attrs.len() && attrs[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= attrs.len() || attrs[i] == b'/' {
            break;
        }
        let name_from = i;
        while i < attrs.len() && !attrs[i].is_ascii_whitespace() && !matches!(attrs[i], b'=' | b'/')
        {
            i += 1;
        }
        let name = &attrs[name_from..i];
        while i < attrs.len() && attrs[i].is_ascii_whitespace() {
            i += 1;
        }
        if i < attrs.len() && attrs[i] == b'=' {
            i += 1;
            while i < attrs.len() && attrs[i].is_ascii_whitespace() {
                i += 1;
            }
            match attrs.get(i) {
                Some(q @ (b'"' | b'\'')) => {
                    let q = *q;
                    i += 1;
                    while i < attrs.len() && attrs[i] != q {
                        i += 1;
                    }
                    i = (i + 1).min(attrs.len());
                }
                _ => {
                    while i < attrs.len() && !attrs[i].is_ascii_whitespace() {
                        i += 1;
                    }
                }
            }
        }
        if name == b"fr" {
            found.push((space_from, i));
        }
        if name.is_empty() {
            // A byte that starts no attribute: step over it.
            i += 1;
        }
    }
    found
}

/// Px in one unit of an SVG length, by the unit's name; a bare number is in
/// px.
fn px_per_unit(unit: &str) -> Option<f64> {
    Some(match unit {
        "" | "px" => 1.0,
        "pt" => 96.0 / 72.0,
        "pc" => 16.0,
        "in" => 96.0,
        "cm" => 96.0 / 2.54,
        "mm" => 96.0 / 25.4,
        _ => return None,
    })
}

/// An SVG length (`width="120"`, `"3cm"`) in px; `None` for a percentage,
/// an unknown unit or a length of no size.
fn length(value: &str) -> Option<f64> {
    let value = value.trim();
    let split = value
        .find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E')))
        .unwrap_or(value.len());
    let (number, unit) = value.split_at(split);
    let px = number.parse::<f64>().ok()? * px_per_unit(unit.trim())?;
    (px.is_finite() && px > 0.0).then_some(px)
}

/// The value of attribute `name` in a start tag's attribute text.
fn attribute<'s>(attrs: &'s str, name: &str) -> Option<&'s str> {
    let mut rest = attrs;
    while let Some(at) = rest.find(name) {
        let before = rest[..at].chars().next_back();
        let after = &rest[at + name.len()..];
        let after_trimmed = after.trim_start();
        if before.is_none_or(char::is_whitespace) && after_trimmed.starts_with('=') {
            let value = after_trimmed[1..].trim_start();
            let quote = value.chars().next()?;
            if quote == '"' || quote == '\'' {
                let body = &value[1..];
                return body.find(quote).map(|end| &body[..end]);
            }
        }
        rest = &rest[at + name.len()..];
    }
    None
}

/// The intrinsic size of the SVG document `svg` in whole px, at least one
/// each way: the root element's `width` and `height`, or its `viewBox`'s
/// where either is missing or a percentage. `None` when neither gives one.
pub fn svg_size(svg: &[u8]) -> Option<(u32, u32)> {
    let text = str::from_utf8(svg).ok()?;
    let mut at = 0;
    // The root element: the first start tag that is not a declaration, a
    // comment or a processing instruction.
    let attrs = loop {
        let open = at + text.get(at..)?.find('<')?;
        let rest = text.get(open + 1..)?;
        if rest.starts_with('?') || rest.starts_with('!') {
            at = open + 1 + rest.find('>')?;
            continue;
        }
        let name_end = rest
            .find(|c: char| c.is_whitespace() || c == '>' || c == '/')
            .unwrap_or(rest.len());
        let name = &rest[..name_end];
        if name.rsplit(':').next() != Some("svg") {
            return None;
        }
        let close = rest.find('>')?;
        break &rest[name_end..close];
    };
    let view_box = attribute(attrs, "viewBox").and_then(|v| {
        let n: Vec<f64> = v
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|s| !s.is_empty())
            .filter_map(|s| s.parse().ok())
            .collect();
        match n.as_slice() {
            [_, _, w, h] if *w > 0.0 && *h > 0.0 => Some((*w, *h)),
            _ => None,
        }
    });
    let width = attribute(attrs, "width").and_then(length);
    let height = attribute(attrs, "height").and_then(length);
    let (w, h) = match (width, height, view_box) {
        (Some(w), Some(h), _) => (w, h),
        (Some(w), None, Some((vw, vh))) => (w, w * vh / vw),
        (None, Some(h), Some((vw, vh))) => (h * vw / vh, h),
        (None, None, Some(size)) => size,
        _ => return None,
    };
    let whole = |v: f64| {
        let v = v.round().clamp(1.0, f64::from(u32::MAX));
        // Clamped to the range of u32 above.
        v as u32
    };
    Some((whole(w), whole(h)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawn(svg: &str) -> String {
        String::from_utf8(as_powerpoint_draws(svg.as_bytes()).into_owned()).expect("UTF-8")
    }

    #[test]
    fn the_focal_radius_of_a_radial_gradient_is_dropped() {
        let svg = r##"<svg><defs><radialGradient id="g" cx="200" cy="150" r="40" fx="224" fy="150" fr="10" spreadMethod="repeat"><stop offset="0" stop-color="#d81b60"/></radialGradient></defs></svg>"##;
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
        let svg = r#"<svg fr="1"><linearGradient fr="2"/><circle fr="3" r="4"/><radialGradient frx="5" xfr="6" r="7" data="fr=1 >"/></svg>"#;
        assert_eq!(drawn(svg), svg);
        assert!(matches!(
            as_powerpoint_draws(svg.as_bytes()),
            Cow::Borrowed(_)
        ));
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

    #[test]
    fn the_size_is_the_roots_width_and_height_or_its_view_box() {
        let size = |s: &str| svg_size(s.as_bytes());
        assert_eq!(
            size(r#"<?xml version="1.0"?><!-- x --><svg width="400" height="300"/>"#),
            Some((400, 300))
        );
        assert_eq!(
            size(r#"<svg viewBox="0 0 100 50"><rect/></svg>"#),
            Some((100, 50))
        );
        assert_eq!(size(r#"<svg width="1in" height="72pt"/>"#), Some((96, 96)));
        // One side and the box's proportion give the other.
        assert_eq!(
            size(r#"<svg width="200" viewBox="0,0,100,50"/>"#),
            Some((200, 100))
        );
        // A percentage is no size of its own.
        assert_eq!(
            size(r#"<svg width="100%" height="100%" viewBox="0 0 30 20"/>"#),
            Some((30, 20))
        );
        assert_eq!(size(r#"<svg xmlns:svg="x" svg:width="1"/>"#), None);
        assert_eq!(size("<html/>"), None);
        assert_eq!(size("not markup"), None);
    }
}

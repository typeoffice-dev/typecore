//! What the tests write the chart parts of the probes' slides from: what their readings state.

use std::fmt::Display;

use serde_json::Value;

/// The text `value` holds.
pub(crate) fn text(value: &Value) -> &str {
    value.as_str().expect("a text")
}

/// The numbers `value` lists.
pub(crate) fn numbers<const N: usize>(value: &Value) -> [f64; N] {
    let list = value.as_array().expect("a list");
    std::array::from_fn(|i| list[i].as_f64().expect("a number"))
}

/// The chart part `held`, the texts it names `§n§` in their places.
pub(crate) fn whole(held: &str, texts: &[&str]) -> String {
    let piece = |(i, piece): (usize, &str)| match (i % 2, piece.parse::<usize>()) {
        (1, Ok(at)) => texts[at].to_owned(),
        _ => piece.to_owned(),
    };
    held.split('§').enumerate().map(piece).collect()
}

/// A fill of `rgb`.
pub(crate) fn solid(rgb: &str) -> String {
    format!(r#"<a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill>"#)
}

/// A line `width` pt wide in `rgb`.
pub(crate) fn stroke(rgb: &str, width: f64) -> String {
    format!(r#"<a:ln w="{}">{}</a:ln>"#, width * 12_700.0, solid(rgb))
}

/// The points `values` of a `c:strCache` or a `c:numCache`.
pub(crate) fn points<T: Display>(values: &[T]) -> String {
    let point = |(i, value): (usize, &T)| format!(r#"<c:pt idx="{i}"><c:v>{value}</c:v></c:pt>"#);
    let count = values.len();
    format!(r#"<c:ptCount val="{count}"/>"#)
        + &values.iter().enumerate().map(point).collect::<String>()
}

/// What `slide` states beside the numbers and names of its case.
pub(crate) fn states(slide: &Value) -> Vec<&str> {
    let states = slide["states"].as_array().into_iter().flatten();
    states.map(text).collect()
}

/// What stands after `name` in the one of `states` that begins with it.
pub(crate) fn stated<'s>(states: &[&'s str], name: &str) -> Option<&'s str> {
    states.iter().find_map(|state| state.strip_prefix(name))
}

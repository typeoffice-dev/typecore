//! The prop-level fixes attached to the diagnostics that name a prop, made from the source
//! ranges of the element the diagnostic is about, and the model paths a safe fix may change
//! (`docs/design/agent-authoring.md`, 「수정안의 등급」).

use std::ops::Range;
use std::sync::Arc;

use typecore_author::{ElementRanges, Literal, LiteralRange, Value, element_at};
use typecore_doc::Files;
use typecore_registry::Node;
use typecore_registry::{Applicability, Code, Diagnostic, Fix, FixKind};

use crate::ast::{source_edit, with_leading_space};
use crate::authoring_unit;
use typecore_author::edit::value_text;

/// Where a diagnostic's element is written, read from the document's files.
struct Found<'f> {
    file: &'f str,
    source: &'f str,
    ranges: ElementRanges,
}

fn found<'f>(files: &'f Files, d: &Diagnostic) -> Option<Found<'f>> {
    let at = d.source.as_ref()?;
    let (file, bytes) = files.get_key_value(&at.file)?;
    let source = std::str::from_utf8(bytes).ok()?;
    let ranges = element_at(file, source, at).ok()??;
    Some(Found {
        file,
        source,
        ranges,
    })
}

/// The literal under the element's props that a diagnostic about `prop` names: the prop
/// itself, else the entry of that name in an object literal under any prop, else the one
/// literal under the props `matches` takes.
fn literal_of<'r>(
    ranges: &'r ElementRanges,
    prop: &str,
    matches: &dyn Fn(&Literal) -> bool,
) -> Option<&'r Value> {
    let name = prop.rsplit('.').next().unwrap_or(prop);
    let mut named = Vec::new();
    let mut any = Vec::new();
    for a in &ranges.attributes {
        if let Some(v) = &a.value {
            if a.name == name
                && let Value::Literal(l) = v
                && matches(&l.value)
            {
                return Some(v);
            }
            collect(v, Some(&a.name), name, matches, &mut named, &mut any);
        }
    }
    match (named.as_slice(), any.as_slice()) {
        ([one], _) => Some(one),
        ([], [one]) => Some(one),
        _ => None,
    }
}

fn collect<'r>(
    value: &'r Value,
    key: Option<&str>,
    name: &str,
    matches: &dyn Fn(&Literal) -> bool,
    named: &mut Vec<&'r Value>,
    any: &mut Vec<&'r Value>,
) {
    match value {
        Value::Literal(l) if matches(&l.value) => {
            if key == Some(name) {
                named.push(value);
            }
            any.push(value);
        }
        Value::Object { entries, .. } => {
            for (k, v) in entries {
                collect(v, Some(k), name, matches, named, any);
            }
        }
        Value::Array { items, .. } => {
            for v in items {
                collect(v, None, name, matches, named, any);
            }
        }
        _ => {}
    }
}

/// The text of a number as a TSX literal or inside a length.
pub fn number(n: f64) -> String {
    let rounded = (n * 10_000.0).round() / 10_000.0;
    if rounded.fract() == 0.0 && rounded.abs() < 1e15 {
        format!("{}", rounded as i64)
    } else {
        format!("{rounded}")
    }
}

/// The fixes of a diagnostic that names a prop, from the source ranges of its element:
/// a choice of prop names for `prop-unknown`, a unit for `unit-missing`, the bound for
/// `value-range`, taking the prop out for `override-redundant`, the theme slot for
/// `hex-theme` and the default design for `design-unknown`. `tree` gives the document's
/// authoring unit.
fn prop_fixes(files: &Files, tree: Option<&Node>, d: &Diagnostic) -> Vec<Fix> {
    let Some(prop) = d.prop.as_deref() else {
        return Vec::new();
    };
    let Some(Found {
        file,
        source,
        ranges,
    }) = found(files, d)
    else {
        return Vec::new();
    };
    let edit = |range: Range<usize>, text: String| source_edit(file, source, range, text);
    match d.code {
        Code::PropUnknown => {
            let Some(a) = ranges.attribute(prop) else {
                return Vec::new();
            };
            d.expected
                .iter()
                .map(|name| {
                    Fix::new(
                        FixKind::RENAME_PROP,
                        &[("prop", prop), ("name", name)],
                        vec![edit(
                            a.range.start..a.range.start + prop.len(),
                            name.clone(),
                        )],
                        Applicability::MaybeIncorrect,
                    )
                })
                .collect()
        }
        Code::UnitMissing => {
            let Some(bare) = d.actual.as_deref().and_then(|a| a.parse::<f64>().ok()) else {
                return Vec::new();
            };
            let Some(Value::Literal(l)) = literal_of(
                &ranges,
                prop,
                &|l| matches!(l, Literal::Number(n) if *n == bare),
            ) else {
                return Vec::new();
            };
            // The unit of the kind of value the field holds; a length takes the document's
            // authoring unit.
            let Some(unit) = d.expected.first().map(|reads_as| {
                reads_as.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == '-')
            }) else {
                return Vec::new();
            };
            let unit = match unit {
                "cm" => tree.map_or("cm", |t| authoring_unit(t).as_str()),
                u => u,
            };
            let text = format!("\"{}{unit}\"", number(bare));
            vec![Fix::new(
                FixKind::WRITE_WITH_UNIT,
                &[("value", &number(bare)), ("text", &text)],
                vec![edit(l.range.clone(), value_text(source, &l.range, &text))],
                Applicability::MaybeIncorrect,
            )]
        }
        Code::ValueRange => {
            let (Some(range), Some(actual)) = (&d.expected_range, d.actual.as_deref()) else {
                return Vec::new();
            };
            let Ok(n) = actual.parse::<f64>() else {
                return Vec::new();
            };
            let bound = match (range.min, range.max) {
                (Some(min), _) if n < min => min,
                (_, Some(max)) if n > max => max,
                _ => return Vec::new(),
            };
            let Some(Value::Literal(l)) = literal_of(
                &ranges,
                prop,
                &|l| matches!(l, Literal::Number(v) if *v == n),
            ) else {
                return Vec::new();
            };
            vec![Fix::new(
                FixKind::CLAMP_VALUE,
                &[("prop", prop), ("bound", &number(bound))],
                vec![edit(l.range.clone(), number(bound))],
                Applicability::MaybeIncorrect,
            )]
        }
        Code::OverrideRedundant => {
            let Some(a) = ranges.attribute(prop) else {
                return Vec::new();
            };
            vec![Fix::new(
                FixKind::REMOVE_INHERITED,
                &[("prop", prop)],
                vec![edit(with_leading_space(source, &a.range), String::new())],
                Applicability::MachineApplicable,
            )]
        }
        Code::HexTheme => {
            let Some(hex) = d.actual.as_deref() else {
                return Vec::new();
            };
            let wanted = hex.trim_start_matches('#').to_ascii_uppercase();
            let Some(Value::Literal(l)) = literal_of(
                &ranges,
                prop,
                &|l| matches!(l, Literal::String(s) if s.trim_start_matches('#').to_ascii_uppercase() == wanted),
            ) else {
                return Vec::new();
            };
            // One slot of that color is the safe fix; several are a choice.
            let applicability = if d.expected.len() == 1 {
                Applicability::MachineApplicable
            } else {
                Applicability::MaybeIncorrect
            };
            d.expected
                .iter()
                .map(|slot| {
                    Fix::new(
                        FixKind::NAME_THEME_COLOR,
                        &[("slot", slot)],
                        vec![edit(l.range.clone(), value_text(source, &l.range, slot))],
                        applicability,
                    )
                })
                .collect()
        }
        Code::DesignUnknown => {
            let (Some(actual), Some(default)) = (d.actual.as_deref(), d.expected.first()) else {
                return Vec::new();
            };
            let Some(Value::Literal(l)) = literal_of(
                &ranges,
                prop,
                &|l| matches!(l, Literal::String(s) if s == actual),
            ) else {
                return Vec::new();
            };
            let text = format!("{default:?}");
            vec![Fix::new(
                FixKind::USE_DEFAULT_DESIGN,
                &[("design", default)],
                vec![edit(l.range.clone(), value_text(source, &l.range, &text))],
                Applicability::MaybeIncorrect,
            )]
        }
        _ => Vec::new(),
    }
}

/// The string literals under an attribute value, objects and arrays entered.
fn string_literals<'v>(value: &'v Value, out: &mut Vec<&'v LiteralRange>) {
    match value {
        Value::Literal(l) if matches!(l.value, Literal::String(_)) => out.push(l),
        Value::Object { entries, .. } => entries.iter().for_each(|(_, v)| string_literals(v, out)),
        Value::Array { items, .. } => items.iter().for_each(|v| string_literals(v, out)),
        _ => {}
    }
}

/// The fix of `term-variant` and `term-spelling-split`: the spelling the diagnostic names
/// written as the one it expects, in the element's own text. The element must write the
/// spelling once among its JSX text and string props; a spelling that came from a variable
/// or a common constant has no place in the element to change, and has no fix.
fn text_fixes(files: &Files, d: &Diagnostic) -> Vec<Fix> {
    let (Some(wanted), Some(actual)) = (d.expected.first(), d.actual.as_deref()) else {
        return Vec::new();
    };
    let Some(Found {
        file,
        source,
        ranges,
    }) = found(files, d)
    else {
        return Vec::new();
    };
    let mut literals: Vec<&LiteralRange> = ranges.texts.iter().collect();
    for a in &ranges.attributes {
        if let Some(v) = &a.value {
            string_literals(v, &mut literals);
        }
    }
    let mut places = Vec::new();
    for l in literals {
        let written = &source[l.range.clone()];
        places.extend(
            written
                .match_indices(actual)
                .map(|(at, _)| l.range.start + at..l.range.start + at + actual.len()),
        );
    }
    let [place] = places.as_slice() else {
        return Vec::new();
    };
    vec![Fix::new(
        FixKind::REPLACE_VALUE,
        &[
            ("wanted", &format!("{wanted:?}")),
            ("actual", &format!("{actual:?}")),
        ],
        vec![source_edit(file, source, place.clone(), wanted.clone())],
        Applicability::MaybeIncorrect,
    )]
}

/// Gives each diagnostic that names a prop, and each term diagnostic, the fixes its element's
/// source ranges make, where it has none.
pub fn attach(files: &Files, tree: Option<&Node>, diagnostics: &mut [Arc<Diagnostic>]) {
    for d in diagnostics.iter_mut().filter(|d| d.fixes.is_empty()) {
        let fixes = fixes_of(files, tree, d);
        if !fixes.is_empty() {
            Arc::make_mut(d).fixes = fixes;
        }
    }
}

/// Whether the fixes of `d` are made from the file it is at: a term diagnostic naming the
/// spelling and the one expected, or a diagnostic naming a prop. Any other has none, made
/// without reading a file.
pub fn reads_file(d: &Diagnostic) -> bool {
    d.source.is_some()
        && match d.code {
            Code::TermVariant | Code::TermSpellingSplit => {
                !d.expected.is_empty() && d.actual.is_some()
            }
            _ => d.prop.is_some(),
        }
}

/// The fixes [`attach`] gives `d`: made from the file `d` is at, and for `unit-missing` from
/// the document's authoring unit, which `tree` gives.
pub fn fixes_of(files: &Files, tree: Option<&Node>, d: &Diagnostic) -> Vec<Fix> {
    match d.code {
        Code::TermVariant | Code::TermSpellingSplit => text_fixes(files, d),
        _ => prop_fixes(files, tree, d),
    }
}

/// The model paths a safe fix of `code` may change, under the path of the element the
/// diagnostic is about (`docs/design/agent-authoring.md`, 「수정안의 등급」); `None` for a
/// code with no safe fix. `prop` is the diagnostic's prop.
pub fn safe_paths(code: Code, prop: Option<&str>) -> Option<&'static [&'static str]> {
    match (code, prop) {
        (Code::OverrideRedundant, Some("frame")) => Some(&["spPr/xfrm"]),
        (Code::OverrideRedundant, Some("size")) => Some(&["txBody"]),
        (Code::HexTheme, _) => Some(&["**/srgbClr", "**/schemeClr"]),
        // The earlier package name builds as the name it stands for: the model is the same.
        (Code::ImportRenamed, _) => Some(&[]),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use typecore_registry::ExpectedRange;
    use typecore_registry::Source;

    use super::*;
    use crate::ast::support::{PATH, apply, files};

    const TEXT: &str = "export default <Page>\n  <Text key=\"t\" frame={{ x: \"1cm\" }} size={12}>Hi</Text>\n  <Box fill=\"#1F4E79\" />\n</Page>;\n";

    fn diagnostic(code: Code, line: u32, prop: &str) -> Diagnostic {
        let mut d = Diagnostic::new(code, "m").prop(prop);
        d.source = Some(Source {
            file: PATH.into(),
            line,
            column: 3,
            end_line: line,
            end_column: 3,
        });
        d
    }

    #[test]
    fn prop_fixes_rename_add_a_unit_clamp_remove_and_name_a_slot() {
        let f = files(TEXT);
        let fixed = |d: Diagnostic| -> Vec<(String, Applicability)> {
            prop_fixes(&f, None, &d)
                .into_iter()
                .map(|x| (apply(TEXT, &x.edits), x.applicability))
                .collect()
        };
        let renamed =
            fixed(diagnostic(Code::PropUnknown, 2, "size").expected(["sizes", "fontSize"]));
        assert_eq!(renamed.len(), 2);
        assert!(renamed[1].0.contains("fontSize={12}"));
        assert!(
            renamed
                .iter()
                .all(|(_, a)| *a == Applicability::MaybeIncorrect)
        );

        let unit = fixed(
            diagnostic(Code::UnitMissing, 2, "sz")
                .actual("12")
                .expected(["0.12pt"]),
        );
        assert_eq!(unit.len(), 1);
        assert!(unit[0].0.contains("size={\"12pt\"}"), "{}", unit[0].0);

        let clamped = fixed(
            diagnostic(Code::ValueRange, 2, "sz")
                .actual("12")
                .expected_range(ExpectedRange {
                    min: Some(100.0),
                    max: Some(400_000.0),
                    unit: None,
                }),
        );
        assert!(clamped[0].0.contains("size={100}"));

        let removed = fixed(diagnostic(Code::OverrideRedundant, 2, "size"));
        assert_eq!(removed[0].1, Applicability::MachineApplicable);
        assert!(removed[0].0.contains("frame={{ x: \"1cm\" }}>Hi"));

        let slot = fixed(
            diagnostic(Code::HexTheme, 3, "fill")
                .actual("#1F4E79")
                .expected(["{ scheme: \"accent1\" }"]),
        );
        assert_eq!(slot[0].1, Applicability::MachineApplicable);
        assert!(slot[0].0.contains("<Box fill={{ scheme: \"accent1\" }} />"));
        let two = fixed(
            diagnostic(Code::HexTheme, 3, "fill")
                .actual("#1f4e79")
                .expected(["{ scheme: \"accent1\" }", "{ scheme: \"tx2\" }"]),
        );
        assert!(two.iter().all(|(_, a)| *a == Applicability::MaybeIncorrect));
        // A prop the element does not write has no fix.
        assert!(fixed(diagnostic(Code::OverrideRedundant, 3, "frame")).is_empty());
    }
}

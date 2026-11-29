//! The checks of a tree's `Variant`s and of a variant value against the literal it replaces.

use std::ops::Range;

use typecore_author::{Literal, Value};
use typecore_registry::variants::Axis;
use typecore_registry::variants::{PageSetting, VariantSettings};
use typecore_registry::{Child, Code, Diagnostic, Node, Prop};

/// Whether a JSON value is of the literal's kind.
pub(super) fn same_kind(written: &Value, value: &serde_json::Value) -> bool {
    use serde_json::Value as J;
    match (written, value) {
        (Value::Literal(l), v) => matches!(
            (&l.value, v),
            (Literal::String(_), J::String(_))
                | (Literal::Number(_), J::Number(_))
                | (Literal::Bool(_), J::Bool(_))
                | (Literal::Null, J::Null)
        ),
        (Value::Object { .. }, J::Object(_)) | (Value::Array { .. }, J::Array(_)) => true,
        _ => false,
    }
}

/// The TSX text that writes `value` where the literal `range` of `source` stands: in braces
/// after an attribute's `=`, as a JavaScript literal anywhere else.
pub(super) fn literal_text(
    source: &str,
    range: &Range<usize>,
    value: &serde_json::Value,
) -> String {
    let json = value.to_string();
    let after_equals = source[..range.start].trim_end().ends_with('=');
    if after_equals {
        format!("{{{json}}}")
    } else {
        json
    }
}

/// The kind of a literal, as a message names it.
pub(super) fn kind_of(written: &Value) -> &'static str {
    match written {
        Value::Literal(l) => match l.value {
            Literal::String(_) => "a string",
            Literal::Number(_) => "a number",
            Literal::Bool(_) => "a boolean",
            Literal::Null => "null",
        },
        Value::Object { .. } => "an object",
        Value::Array { .. } => "an array",
        _ => "a computed value",
    }
}

/// `variant-invalid` at each `Variant` of the tree whose `only` or `except` is not an object of
/// option id lists by axis, or names an axis or an option the settings lack.
pub(crate) fn variant_findings<S: PageSetting>(
    root: &Node,
    config: &str,
    settings: &VariantSettings<S>,
) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    visit_variants(root, &mut |n: &Node| {
        for (name, value) in &n.props {
            if name != "only" && name != "except" {
                out.push(
                    Diagnostic::new(Code::PropUnknown, format!("<Variant> has no prop {name}"))
                        .prop(name.as_str())
                        .expected(["only", "except"])
                        .at(n),
                );
                continue;
            }
            let Prop::Object(axes) = value else {
                out.push(
                    Diagnostic::new(
                        Code::VariantInvalid,
                        format!("<Variant> {name} is an object of option id lists by axis"),
                    )
                    .prop(name.as_str())
                    .at(n),
                );
                continue;
            };
            for (axis_name, ids) in axes {
                let Some(axis) = Axis::parse(axis_name) else {
                    out.push(
                        Diagnostic::new(
                            Code::VariantInvalid,
                            format!(
                                "<Variant> {name} names {axis_name:?}, which is no variant axis"
                            ),
                        )
                        .prop(name.as_str())
                        .expected(Axis::ALL.map(Axis::as_str))
                        .at(n),
                    );
                    continue;
                };
                let Prop::List(ids) = ids else {
                    out.push(
                        Diagnostic::new(
                            Code::VariantInvalid,
                            format!("<Variant> {name}.{axis} is a list of option ids"),
                        )
                        .prop(name.as_str())
                        .at(n),
                    );
                    continue;
                };
                for id in ids {
                    let known = matches!(id, Prop::String(s) if settings.has(axis, s));
                    if !known {
                        let offered: Vec<&str> =
                            settings.options(axis).into_iter().map(|(i, _)| i).collect();
                        out.push(
                            Diagnostic::new(
                                Code::VariantInvalid,
                                format!(
                                    "<Variant> {name}.{axis} names {id:?}, which the {axis} axis \
                                     of {config} does not have"
                                ),
                            )
                            .prop(name.as_str())
                            .expected(offered)
                            .at(n),
                        );
                    }
                }
            }
        }
    });
    out
}

fn visit_variants(node: &Node, visit: &mut impl FnMut(&Node)) {
    for child in &node.children {
        if let Child::Node(n) = child {
            if n.component == typecore_registry::variants::VARIANT {
                visit(n);
            }
            visit_variants(n, visit);
        }
    }
}

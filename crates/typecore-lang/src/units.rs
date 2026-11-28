//! Lengths as a document's author writes them: every box and distance a query returns is in
//! the document's authoring unit, with its EMU beside it (`docs/design/agent-authoring.md`,
//! layout report: no EMU is handed over without its authoring unit).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use typecore_registry::{Child, Node, Prop};

/// EMU in a centimetre.
const EMU_PER_CM: f64 = 360_000.0;
/// EMU in an inch.
const EMU_PER_IN: f64 = 914_400.0;

/// The unit a document's lengths are written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum AuthoringUnit {
    Cm,
    In,
}

impl AuthoringUnit {
    /// Every unit a document's lengths are written in: the closed list a screen that names
    /// units covers.
    pub const ALL: &'static [AuthoringUnit] = &[AuthoringUnit::Cm, AuthoringUnit::In];

    fn emu(self) -> f64 {
        match self {
            AuthoringUnit::Cm => EMU_PER_CM,
            AuthoringUnit::In => EMU_PER_IN,
        }
    }

    /// `emu` in this unit, to a thousandth.
    pub fn of(self, emu: i64) -> f64 {
        (emu as f64 / self.emu() * 1000.0).round() / 1000.0
    }

    pub fn as_str(self) -> &'static str {
        match self {
            AuthoringUnit::Cm => "cm",
            AuthoringUnit::In => "in",
        }
    }
}

/// The unit the document's sources write their lengths in: `in` where the evaluated tree's
/// string props carry more inch lengths than metric ones (`cm`, `mm`), else `cm`, which
/// is also the unit of a tree that writes no length with a unit (an imported document, whose
/// lengths are EMU numbers).
pub fn authoring_unit(root: &Node) -> AuthoringUnit {
    let mut metric = 0usize;
    let mut inch = 0usize;
    count_node(root, &mut metric, &mut inch);
    if inch > metric {
        AuthoringUnit::In
    } else {
        AuthoringUnit::Cm
    }
}

fn count_node(node: &Node, metric: &mut usize, inch: &mut usize) {
    for prop in node.props.values() {
        count_prop(prop, metric, inch);
    }
    for child in &node.children {
        if let Child::Node(n) = child {
            count_node(n, metric, inch);
        }
    }
}

fn count_prop(prop: &Prop, metric: &mut usize, inch: &mut usize) {
    match prop {
        Prop::String(s) => {
            for token in s.split_whitespace() {
                let number = |suffix: &str| {
                    token
                        .strip_suffix(suffix)
                        .is_some_and(|n| !n.is_empty() && n.parse::<f64>().is_ok())
                };
                if number("cm") || number("mm") {
                    *metric += 1;
                } else if number("in") {
                    *inch += 1;
                }
            }
        }
        Prop::List(items) => {
            for item in items {
                count_prop(item, metric, inch);
            }
        }
        Prop::Object(fields) => {
            for value in fields.values() {
                count_prop(value, metric, inch);
            }
        }
        Prop::Null | Prop::Bool(_) | Prop::Number(_) => {}
    }
}

/// A distance in the authoring unit, with its EMU.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, JsonSchema)]
pub struct Length {
    pub value: f64,
    pub unit: AuthoringUnit,
    pub emu: i64,
}

impl Length {
    pub fn new(emu: i64, unit: AuthoringUnit) -> Self {
        Length {
            value: unit.of(emu),
            unit,
            emu,
        }
    }
}

/// A box in EMU.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct EmuRect {
    pub x: i64,
    pub y: i64,
    pub cx: i64,
    pub cy: i64,
}

/// A box in the authoring unit, from the part's top left corner, with its EMU.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Rect {
    pub unit: AuthoringUnit,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub emu: EmuRect,
}

impl Rect {
    pub fn new(emu: EmuRect, unit: AuthoringUnit) -> Self {
        Rect {
            unit,
            x: unit.of(emu.x),
            y: unit.of(emu.y),
            width: unit.of(emu.cx),
            height: unit.of(emu.cy),
            emu,
        }
    }
}

/// A size in the authoring unit, with its EMU.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, JsonSchema)]
pub struct Size {
    pub unit: AuthoringUnit,
    pub width: f64,
    pub height: f64,
    pub cx: i64,
    pub cy: i64,
}

impl Size {
    pub fn new(cx: i64, cy: i64, unit: AuthoringUnit) -> Self {
        Size {
            unit,
            width: unit.of(cx),
            height: unit.of(cy),
            cx,
            cy,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_unit_is_the_one_the_tree_writes_most() {
        let metric = Node::new("Section")
            .prop("frame", Prop::String("1cm".into()))
            .prop("padding", Prop::String("8pt 10mm".into()));
        assert_eq!(authoring_unit(&metric), AuthoringUnit::Cm);
        let inch = Node::new("Section").child(
            Node::new("TextBox")
                .prop("x", Prop::String("1in".into()))
                .prop("y", Prop::String("2.5in".into()))
                .prop("w", Prop::String("3cm".into())),
        );
        assert_eq!(authoring_unit(&inch), AuthoringUnit::In);
        // A word ending in the letters of a unit is not a length.
        let words = Node::new("Section").prop("name", Prop::String("Begin within".into()));
        assert_eq!(authoring_unit(&words), AuthoringUnit::Cm);
    }

    /// The variants of `enum AuthoringUnit` as the source declares them, in order.
    fn declared() -> Vec<String> {
        let source = include_str!("units.rs");
        let start = source.find("pub enum AuthoringUnit {").expect("the enum");
        let body = &source[start..];
        body[..body.find("\n}").expect("the enum ends")]
            .lines()
            .skip(1)
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with("//") && !l.starts_with('#'))
            .map(|l| l.trim_end_matches(',').to_string())
            .collect()
    }

    #[test]
    fn all_is_every_declared_authoring_unit_and_each_names_itself_as_it_serializes() {
        let all: Vec<String> = AuthoringUnit::ALL
            .iter()
            .map(|u| format!("{u:?}"))
            .collect();
        assert_eq!(all, declared());
        for unit in AuthoringUnit::ALL {
            assert_eq!(serde_json::to_value(unit).unwrap(), unit.as_str());
        }
    }

    #[test]
    fn a_length_is_given_to_a_thousandth_of_its_unit() {
        assert_eq!(AuthoringUnit::Cm.of(12_192_000), 33.867);
        assert_eq!(AuthoringUnit::In.of(12_192_000), 13.333);
        assert_eq!(Length::new(457_200, AuthoringUnit::In).value, 0.5);
    }
}

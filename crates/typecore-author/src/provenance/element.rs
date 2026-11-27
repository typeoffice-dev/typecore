//! What an element gives a prop or a text child: its attributes, spreads and children.

use oxc::syntax::identifier::is_white_space_single_line;
use oxc::syntax::line_terminator::is_line_terminator;
use oxc::syntax::xml_entities::decode_entities;

use super::*;

impl<'a> Module<'a, '_, '_, '_> {
    pub(super) fn lookup(&self, element: &'a JSXElement<'a>, want: &Want, site: usize) -> Lookup {
        let into = |found: Option<LiteralSite>| match found {
            Some(s) => Lookup::Found(s),
            None => Lookup::Unresolved,
        };
        match want {
            Want::Text(index) => into(self.text_child(element, *index, site)),
            Want::Prop(path) => {
                let Some((name, rest)) = path.split_first() else {
                    return Lookup::Unresolved;
                };
                let mut spread = false;
                // The last attribute naming the prop wins; a spread after it may give it too.
                for item in element.opening_element.attributes.iter().rev() {
                    match item {
                        JSXAttributeItem::Attribute(a) if attribute_name(&a.name) == *name => {
                            return into(match &a.value {
                                Some(JSXAttributeValue::StringLiteral(s)) if rest.is_empty() => {
                                    self.found(
                                        s.span,
                                        Literal::String(decoded(&s.value)),
                                        Form::JsxAttribute,
                                        site,
                                    )
                                }
                                Some(JSXAttributeValue::ExpressionContainer(c)) => {
                                    match &c.expression {
                                        JSXExpression::EmptyExpression(_) => None,
                                        e => self.expr(e.to_expression(), rest, site),
                                    }
                                }
                                _ => None,
                            });
                        }
                        JSXAttributeItem::SpreadAttribute(s) => {
                            spread = true;
                            if let Some(found) = self.expr(&s.argument, path, site) {
                                return Lookup::Found(found);
                            }
                        }
                        JSXAttributeItem::Attribute(_) => {}
                    }
                }
                if name == "children" {
                    let children = written_children(element);
                    if children.is_empty() {
                        return if spread {
                            Lookup::Unresolved
                        } else {
                            Lookup::Absent
                        };
                    }
                    // One child is the prop itself, several are a list of them.
                    let (child, rest) = if children.len() == 1 {
                        (children[0], rest)
                    } else {
                        let Some((i, rest)) = rest.split_first() else {
                            return Lookup::Unresolved;
                        };
                        match i.parse::<usize>().ok().and_then(|i| children.get(i)) {
                            Some(c) => (*c, rest),
                            None => return Lookup::Unresolved,
                        }
                    };
                    return into(match child {
                        JSXChild::Text(t) if rest.is_empty() => self.found(
                            t.span,
                            Literal::String(clean_text(&t.value)),
                            Form::JsxText,
                            site,
                        ),
                        JSXChild::ExpressionContainer(c) => match &c.expression {
                            JSXExpression::EmptyExpression(_) => None,
                            e => self.expr(e.to_expression(), rest, site),
                        },
                        _ => None,
                    });
                }
                if spread {
                    Lookup::Unresolved
                } else {
                    Lookup::Absent
                }
            }
        }
    }

    /// The text child at `index` of the node's children, mapped onto the children written
    /// in the element: text and literal expressions give one child each, elements one
    /// node, and a single other expression gives whatever the rest of the children are.
    pub(super) fn text_child(
        &self,
        element: &'a JSXElement<'a>,
        index: usize,
        site: usize,
    ) -> Option<LiteralSite> {
        enum Slot<'a> {
            One(&'a JSXChild<'a>),
            Many(&'a Expression<'a>),
            Unknown,
        }
        let slots: Vec<Slot<'a>> = written_children(element)
            .into_iter()
            .map(|c| match c {
                JSXChild::Text(_) | JSXChild::Element(_) => Slot::One(c),
                JSXChild::ExpressionContainer(e) => match &e.expression {
                    JSXExpression::EmptyExpression(_) => Slot::Unknown,
                    x => match literal(x.to_expression()) {
                        Some(_) => Slot::One(c),
                        None => Slot::Many(x.to_expression()),
                    },
                },
                JSXChild::Fragment(_) | JSXChild::Spread(_) => Slot::Unknown,
            })
            .collect();
        let total = self.r.node.children.len();
        let many: Vec<usize> = slots
            .iter()
            .enumerate()
            .filter(|(_, s)| !matches!(s, Slot::One(_)))
            .map(|(i, _)| i)
            .collect();
        let (slot, within) = match many.as_slice() {
            [] if slots.len() == total => (slots.get(index)?, None),
            [p] => {
                let cover = (total + 1).checked_sub(slots.len())?;
                if index < *p {
                    (&slots[index], None)
                } else if index >= p + cover {
                    (slots.get(index + 1 - cover)?, None)
                } else {
                    (&slots[*p], (cover > 1).then_some(index - p))
                }
            }
            _ => return None,
        };
        match slot {
            Slot::One(JSXChild::Text(t)) => self.found(
                t.span,
                Literal::String(clean_text(&t.value)),
                Form::JsxText,
                site,
            ),
            Slot::One(JSXChild::ExpressionContainer(c)) => match &c.expression {
                JSXExpression::EmptyExpression(_) => None,
                e => self.expr(e.to_expression(), &[], site),
            },
            Slot::Many(e) => {
                let path: Vec<String> = within.map(|i| i.to_string()).into_iter().collect();
                self.expr(e, &path, site)
            }
            _ => None,
        }
    }
}

fn attribute_name(name: &JSXAttributeName<'_>) -> String {
    match name {
        JSXAttributeName::Identifier(id) => id.name.to_string(),
        JSXAttributeName::NamespacedName(n) => format!("{}:{}", n.namespace.name, n.name.name),
    }
}

/// An element's children as the JSX runtime receives them: text that is only whitespace
/// with a line break and empty expressions left out.
fn written_children<'a>(element: &'a JSXElement<'a>) -> Vec<&'a JSXChild<'a>> {
    element
        .children
        .iter()
        .filter(|c| match c {
            JSXChild::Text(t) => !clean_text(&t.value).is_empty(),
            JSXChild::ExpressionContainer(e) => {
                !matches!(e.expression, JSXExpression::EmptyExpression(_))
            }
            _ => true,
        })
        .collect()
}

/// JSX text as the JSX transform hands it on: the first line trimmed at its end, the last
/// at its start, the lines between at both; lines left empty dropped, the rest joined with
/// a space, and character references decoded in each line.
pub(crate) fn clean_text(raw: &str) -> String {
    let mut lines = Vec::new();
    let mut first = Some(0);
    let mut last = None;
    for (i, c) in raw.char_indices() {
        if is_line_terminator(c) {
            if let (Some(f), Some(l)) = (first, last) {
                lines.push(decoded(&raw[f..l]));
            }
            first = None;
        } else if !is_white_space_single_line(c) {
            last = Some(i + c.len_utf8());
            first.get_or_insert(i);
        }
    }
    if let Some(f) = first {
        lines.push(decoded(&raw[f..]));
    }
    lines.join(" ")
}

/// `text` with its character references (`&amp;`, `&#38;`) decoded, as the JSX transform
/// decodes JSX text and attribute strings.
pub(crate) fn decoded(text: &str) -> String {
    let allocator = Allocator::default();
    let mut out = None;
    decode_entities(text, &mut out, text.len(), &allocator);
    out.map_or_else(|| text.to_string(), |s| s.as_str().to_string())
}

//! A function component made of selected JSX, in the module the JSX is written in.

use std::ops::Range;

use oxc::ast::AstKind;
use oxc::semantic::Semantic;
use oxc::span::GetSpan;

use super::{
    EditError, Patch, deeper, fail, is_identifier, js_string, lifted, line_start, parsed, reindent,
};
use crate::provenance::{clean_text, decoded};

/// A value of the selected JSX checked to become a parameter of the new component.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checked {
    /// The value as written: a JSX attribute string with its quotes, an expression, or JSX
    /// text.
    pub range: Range<usize>,
    /// The parameter's name.
    pub name: String,
    /// The name a panel shows for it, written as the parameter's doc comment.
    pub label: Option<String>,
}

/// How a checked value is written, and what that makes of it.
struct Param {
    range: Range<usize>,
    name: String,
    label: Option<String>,
    /// What replaces the value in the component.
    body: String,
    /// The value as an expression.
    value: String,
    /// The TypeScript type of the value.
    ty: &'static str,
    /// Whether the value reads a binding of the scope the JSX stands in, so it stays at the
    /// call as an attribute rather than becoming the parameter's default.
    local: bool,
}

/// What the module says of the selection.
struct Read {
    params: Vec<Param>,
    /// A binding the selection reads from the scope around it that no checked value covers.
    free: Option<String>,
    /// The module's own bindings the selection reads outside the checked values, its
    /// imports and the components its JSX names included, in source order, each once.
    module: Vec<String>,
    /// Where the top-level statement holding the selection starts.
    statement: usize,
    /// Whether the module already binds the component's name.
    taken: bool,
}

/// Whether a node is an expression a value can be written as.
fn is_expression(kind: &AstKind<'_>) -> bool {
    matches!(
        kind,
        AstKind::IdentifierReference(_)
            | AstKind::StaticMemberExpression(_)
            | AstKind::ComputedMemberExpression(_)
            | AstKind::CallExpression(_)
            | AstKind::ObjectExpression(_)
            | AstKind::ArrayExpression(_)
            | AstKind::BinaryExpression(_)
            | AstKind::LogicalExpression(_)
            | AstKind::ConditionalExpression(_)
            | AstKind::UnaryExpression(_)
            | AstKind::NullLiteral(_)
    )
}

fn inside(outer: &Range<usize>, inner: &Range<usize>) -> bool {
    outer.start <= inner.start && inner.end <= outer.end
}

/// The ranges of the selected elements, starting at `starts`: siblings in order, each
/// written as a child of the same element.
fn selected(semantic: &Semantic<'_>, starts: &[usize]) -> Option<Vec<Range<usize>>> {
    let nodes = semantic.nodes();
    let mut parent = None;
    let mut out = Vec::new();
    for start in starts {
        let (id, range) = nodes.iter().find_map(|n| match n.kind() {
            AstKind::JSXElement(e) if e.span.start as usize == *start => {
                Some((n.id(), e.span.start as usize..e.span.end as usize))
            }
            _ => None,
        })?;
        let p = nodes.parent_id(id);
        if !matches!(
            nodes.kind(p),
            AstKind::JSXElement(_) | AstKind::JSXFragment(_)
        ) {
            return None;
        }
        if parent.is_some_and(|q| q != p) {
            return None;
        }
        parent = Some(p);
        out.push(range);
    }
    out.sort_by_key(|r| r.start);
    Some(out)
}

fn read(
    source: &str,
    semantic: &Semantic<'_>,
    selection: &Range<usize>,
    checked: &[Checked],
    name: &str,
) -> Result<Read, EditError> {
    let scoping = semantic.scoping();
    let nodes = semantic.nodes();
    let root = scoping.root_scope_id();
    // A reference to a binding declared outside the selection and below the module scope.
    let local_ref = |span: &Range<usize>| -> Option<String> {
        nodes.iter().find_map(|n| match n.kind() {
            AstKind::IdentifierReference(r)
                if inside(span, &(r.span.start as usize..r.span.end as usize)) =>
            {
                let symbol = scoping.get_reference(r.reference_id.get()?).symbol_id()?;
                let declared = scoping.symbol_span(symbol);
                let declared = declared.start as usize..declared.end as usize;
                (scoping.symbol_scope_id(symbol) != root && !inside(selection, &declared))
                    .then(|| r.name.to_string())
            }
            _ => None,
        })
    };
    let mut params = Vec::new();
    for c in checked {
        if !is_identifier(&c.name) {
            return fail(format!("`{}` is not an identifier", c.name));
        }
        if !inside(selection, &c.range) {
            return fail(format!(
                "the checked value `{}` is not in the selected JSX",
                c.name
            ));
        }
        let text = &source[c.range.clone()];
        let param = |body: String, value: String, ty, local| Param {
            range: c.range.clone(),
            name: c.name.clone(),
            label: c.label.clone(),
            body,
            value,
            ty,
            local,
        };
        let found = nodes.iter().find_map(|n| {
            let span = n.kind().span();
            if span.start as usize != c.range.start || span.end as usize != c.range.end {
                return None;
            }
            Some(match n.kind() {
                AstKind::StringLiteral(s)
                    if matches!(nodes.parent_kind(n.id()), AstKind::JSXAttribute(_)) =>
                {
                    param(
                        format!("{{{}}}", c.name),
                        js_string(&decoded(&s.value)),
                        "string",
                        false,
                    )
                }
                AstKind::JSXText(t) => {
                    let raw = t.value.as_str();
                    let lead = raw.len() - raw.trim_start().len();
                    let trail = raw.len() - raw.trim_end().len();
                    Param {
                        range: c.range.start + lead..c.range.end - trail,
                        ..param(
                            format!("{{{}}}", c.name),
                            js_string(&clean_text(raw)),
                            "string",
                            false,
                        )
                    }
                }
                AstKind::StringLiteral(_) | AstKind::TemplateLiteral(_) => {
                    param(c.name.clone(), text.to_string(), "string", false)
                }
                AstKind::NumericLiteral(_) => {
                    param(c.name.clone(), text.to_string(), "number", false)
                }
                AstKind::BooleanLiteral(_) => {
                    param(c.name.clone(), text.to_string(), "boolean", false)
                }
                kind if is_expression(&kind) => {
                    let local = local_ref(&c.range).is_some();
                    param(c.name.clone(), text.to_string(), "any", local)
                }
                _ => return None,
            })
        });
        match found {
            Some(p) => params.push(p),
            None => {
                return fail(format!(
                    "the checked value `{}` is no attribute string, expression or JSX text",
                    c.name
                ));
            }
        }
    }
    // A binding read from the scope around the selection must be a checked value.
    let free = nodes.iter().find_map(|n| match n.kind() {
        AstKind::IdentifierReference(r) => {
            let at = r.span.start as usize..r.span.end as usize;
            if !inside(selection, &at) || checked.iter().any(|c| inside(&c.range, &at)) {
                return None;
            }
            let symbol = scoping.get_reference(r.reference_id.get()?).symbol_id()?;
            let declared = scoping.symbol_span(symbol);
            let declared = declared.start as usize..declared.end as usize;
            (scoping.symbol_scope_id(symbol) != root && !inside(selection, &declared))
                .then(|| r.name.to_string())
        }
        _ => None,
    });
    let mut module = Vec::new();
    for n in nodes.iter() {
        let AstKind::IdentifierReference(r) = n.kind() else {
            continue;
        };
        let at = r.span.start as usize..r.span.end as usize;
        if !inside(selection, &at) || checked.iter().any(|c| inside(&c.range, &at)) {
            continue;
        }
        let Some(symbol) = r
            .reference_id
            .get()
            .and_then(|id| scoping.get_reference(id).symbol_id())
        else {
            continue;
        };
        let name = r.name.to_string();
        if scoping.symbol_scope_id(symbol) == root && !module.contains(&name) {
            module.push(name);
        }
    }
    let statement = semantic
        .nodes()
        .program()
        .body
        .iter()
        .find(|s| inside(&(s.span().start as usize..s.span().end as usize), selection))
        .map_or(0, |s| s.span().start as usize);
    let taken = scoping.get_binding(root, name.into()).is_some();
    Ok(Read {
        params,
        free,
        module,
        statement,
        taken,
    })
}

/// Where a declaration put above the statement at `statement` goes: before the comment
/// lines that sit right above it.
fn above(source: &str, statement: usize) -> usize {
    let mut at = line_start(source, statement);
    while at > 0 {
        let prev = line_start(source, at - 1);
        let line = source[prev..at].trim();
        if line.starts_with("//") || line.starts_with("/*") || line.starts_with('*') {
            at = prev;
        } else {
            break;
        }
    }
    at
}

/// Makes a function component named `name` of the sibling JSX elements starting at
/// `starts` in the module `path` (`source`), declared above the top-level statement that
/// holds them, and puts a call of it in their place. Each checked value becomes a
/// parameter: a value that reads only module bindings becomes the parameter's default and
/// the call gives nothing for it, a value that reads a binding of the scope around the
/// selection (a parameter, a `map` item) is given by the call as an attribute. A binding of
/// that scope the selection reads outside every checked value answers an error, since the
/// component cannot see it.
pub fn make_component(
    path: &str,
    source: &str,
    starts: &[usize],
    name: &str,
    checked: &[Checked],
) -> Result<Vec<Patch>, EditError> {
    if !is_identifier(name) || !name.starts_with(|c: char| c.is_ascii_uppercase()) {
        return fail(format!(
            "`{name}` is not a component name: it starts with a capital"
        ));
    }
    let Selected {
        count,
        selection,
        read,
        jsx,
    } = select(path, source, starts, name, checked)?;
    if read.taken {
        return fail(format!("{path}: `{name}` is already bound in the module"));
    }
    if let Some(free) = &read.free {
        return fail(format!(
            "the selection reads `{free}` from the scope around it: check it as a parameter"
        ));
    }
    let params = read.params;
    let inner = deeper(source, "");
    let jsx_indent = deeper(source, &inner);
    let jsx = if count > 1 {
        let child = deeper(source, &jsx_indent);
        format!("<>\n{child}{}\n{jsx_indent}</>", reindent(&jsx, &child))
    } else {
        reindent(&jsx, &jsx_indent)
    };
    let pattern: Vec<String> = params
        .iter()
        .map(|p| {
            if p.local {
                p.name.clone()
            } else {
                format!("{} = {}", p.name, p.value)
            }
        })
        .collect();
    let types: Vec<String> = params
        .iter()
        .map(|p| {
            let doc = p
                .label
                .as_ref()
                .map(|l| format!("/** {} */ ", l.replace("*/", "* /")))
                .unwrap_or_default();
            let optional = if p.local { "" } else { "?" };
            format!("{doc}{}{optional}: {}", p.name, p.ty)
        })
        .collect();
    let signature = if params.is_empty() {
        String::new()
    } else {
        format!("{{ {} }}: {{ {} }}", pattern.join(", "), types.join("; "))
    };
    let declaration = format!(
        "function {name}({signature}) {{\n{inner}return (\n{jsx_indent}{jsx}\n{inner});\n}}\n\n"
    );
    let attributes: String = params
        .iter()
        .filter(|p| p.local)
        .map(|p| format!(" {}={{{}}}", p.name, p.value))
        .collect();
    Ok(vec![
        Patch::insert(path, above(source, read.statement), declaration),
        Patch::new(path, selection, format!("<{name}{attributes} />")),
    ])
}

/// The selection read: how many elements, their range, what the module says of them, and
/// their JSX with each checked value replaced by its parameter, its lines taken back to no
/// indentation.
struct Selected {
    count: usize,
    selection: Range<usize>,
    read: Read,
    jsx: String,
}

fn select(
    path: &str,
    source: &str,
    starts: &[usize],
    name: &str,
    checked: &[Checked],
) -> Result<Selected, EditError> {
    if starts.is_empty() {
        return fail("no element is selected");
    }
    for (i, a) in checked.iter().enumerate() {
        if checked[..i].iter().any(|b| b.name == a.name) {
            return fail(format!("two checked values are named `{}`", a.name));
        }
    }
    let (selection, read) = parsed(path, source, |_, semantic| {
        let ranges = selected(semantic, starts)?;
        let selection = ranges.first()?.start..ranges.last()?.end;
        Some((
            ranges.len(),
            selection.clone(),
            read(source, semantic, &selection, checked, name),
        ))
    })?
    .map_or_else(
        || {
            fail(format!(
                "{path}: the selection is not sibling JSX elements written as children"
            ))
        },
        |(count, selection, read)| read.map(|r| ((count, selection), r)),
    )?;
    let (count, selection) = selection;
    // The selected JSX with each checked value replaced by its parameter.
    let mut params: Vec<&Param> = read.params.iter().collect();
    params.sort_by_key(|p| p.range.start);
    let mut body = String::new();
    let mut at = selection.start;
    for p in &params {
        body.push_str(&source[at..p.range.start]);
        body.push_str(&p.body);
        at = p.range.end;
    }
    body.push_str(&source[at..selection.end]);
    // `lifted` measures the first line's indentation in the module; the body is cut from
    // it, so shift the same way.
    let mut s = String::from(&source[line_start(source, selection.start)..selection.start]);
    s.push_str(&body);
    let start = selection.start - line_start(source, selection.start);
    let jsx = lifted(&s, &(start..s.len()));
    Ok(Selected {
        count,
        selection,
        read,
        jsx,
    })
}

/// A value of a design made of selected JSX: a role the call gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesignParam {
    pub name: String,
    pub label: Option<String>,
    /// The value as an expression, which the call gives.
    pub value: String,
    /// The TypeScript type of the value: `string`, `number`, `boolean` or `any`.
    pub ty: &'static str,
}

/// A design made of selected JSX (`docs/design/component-model.md`, 「라이브러리 컴포넌트와
/// 문서 컴포넌트」): every checked value a parameter the call gives, and the JSX that draws
/// them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesignParts {
    /// In the order the values are written.
    pub params: Vec<DesignParam>,
    /// The selected JSX with each checked value replaced by its parameter, at no
    /// indentation; a fragment around more than one element.
    pub jsx: String,
    /// The range the selected elements take, which a call of the component replaces.
    pub selection: Range<usize>,
    /// The module's own bindings the JSX reads outside the checked values, the components
    /// it names included: the design's module has to import each.
    pub reads: Vec<String>,
}

/// The parts of a design made of the sibling JSX elements starting at `starts` in the
/// module `path` (`source`), each checked value a parameter the call gives. A binding of the
/// scope around the selection that no checked value covers answers an error.
pub fn design_parts(
    path: &str,
    source: &str,
    starts: &[usize],
    checked: &[Checked],
) -> Result<DesignParts, EditError> {
    let Selected {
        count,
        selection,
        read,
        jsx,
    } = select(path, source, starts, "", checked)?;
    if let Some(free) = &read.free {
        return fail(format!(
            "the selection reads `{free}` from the scope around it: check it as a value"
        ));
    }
    let jsx = if count > 1 {
        format!("<>\n{}\n</>", reindent(&jsx, "  "))
    } else {
        jsx
    };
    let mut params: Vec<&Param> = read.params.iter().collect();
    params.sort_by_key(|p| p.range.start);
    Ok(DesignParts {
        params: params
            .into_iter()
            .map(|p| DesignParam {
                name: p.name.clone(),
                label: p.label.clone(),
                value: p.value.clone(),
                ty: p.ty,
            })
            .collect(),
        jsx,
        selection,
        reads: read.module,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::support::apply;

    const SLIDE: &str = "import { Shape, Slide, TextBox } from \"@slideglance/components\";\n\nconst brand = \"#1F4E79\";\n\n// The plan slide.\nexport default function Plan({ items }) {\n  return (\n    <Slide>\n      <Shape fill={brand} name=\"Badge\" />\n      <TextBox size={12}>Plan</TextBox>\n      {items.map((it) => (\n        <TextBox key={it}>{it}</TextBox>\n      ))}\n    </Slide>\n  );\n}\n";

    fn at(of: &str) -> usize {
        SLIDE.find(of).unwrap()
    }

    #[test]
    fn selected_siblings_become_a_component_with_checked_defaults() {
        let name = at("\"Badge\"");
        let text = at(">Plan<") + 1;
        let patches = make_component(
            "slides/plan.tsx",
            SLIDE,
            &[at("<Shape"), at("<TextBox size")],
            "Badge",
            &[
                Checked {
                    range: name..name + 7,
                    name: "label".into(),
                    label: Some("Label".into()),
                },
                Checked {
                    range: text..text + 4,
                    name: "title".into(),
                    label: None,
                },
            ],
        )
        .unwrap();
        assert_eq!(
            apply(SLIDE, &patches),
            "import { Shape, Slide, TextBox } from \"@slideglance/components\";\n\nconst brand = \"#1F4E79\";\n\nfunction Badge({ label = \"Badge\", title = \"Plan\" }: { /** Label */ label?: string; title?: string }) {\n  return (\n    <>\n      <Shape fill={brand} name={label} />\n      <TextBox size={12}>{title}</TextBox>\n    </>\n  );\n}\n\n// The plan slide.\nexport default function Plan({ items }) {\n  return (\n    <Slide>\n      <Badge />\n      {items.map((it) => (\n        <TextBox key={it}>{it}</TextBox>\n      ))}\n    </Slide>\n  );\n}\n"
        );
    }

    #[test]
    fn a_value_of_the_scope_around_stays_at_the_call() {
        let element = at("<TextBox key={it}>");
        let key = at("{it}>") + 1;
        let child = at(">{it}<") + 2;
        let free = make_component("slides/plan.tsx", SLIDE, &[element], "Item", &[]);
        assert!(free.is_err(), "{free:?}");
        // The element sits in a map callback, not as a child: it cannot be replaced as is.
        let patches = make_component(
            "slides/plan.tsx",
            SLIDE,
            &[element],
            "Item",
            &[
                Checked {
                    range: key..key + 2,
                    name: "id".into(),
                    label: None,
                },
                Checked {
                    range: child..child + 2,
                    name: "text".into(),
                    label: None,
                },
            ],
        );
        assert!(patches.is_err(), "{patches:?}");
        assert!(make_component("slides/plan.tsx", SLIDE, &[at("<Shape")], "badge", &[]).is_err());
        assert!(make_component("slides/plan.tsx", SLIDE, &[at("<Shape")], "Plan", &[]).is_err());
    }

    #[test]
    fn a_local_value_becomes_a_call_attribute() {
        let source = "export default function Plan({ title }) {\n  return (\n    <Slide>\n      <TextBox>{title}</TextBox>\n    </Slide>\n  );\n}\n";
        let title = source.find("{title}<").unwrap() + 1;
        let patches = make_component(
            "a.tsx",
            source,
            &[source.find("<TextBox").unwrap()],
            "Heading",
            &[Checked {
                range: title..title + 5,
                name: "text".into(),
                label: None,
            }],
        )
        .unwrap();
        assert_eq!(
            apply(source, &patches),
            "function Heading({ text }: { text: any }) {\n  return (\n    <TextBox>{text}</TextBox>\n  );\n}\n\nexport default function Plan({ title }) {\n  return (\n    <Slide>\n      <Heading text={title} />\n    </Slide>\n  );\n}\n"
        );
    }
}

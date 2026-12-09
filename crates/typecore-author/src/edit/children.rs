//! An element put at a place among a parent element's children, or moved there.

use std::borrow::Cow;
use std::ops::Range;

use oxc::ast::AstKind;
use oxc::ast::ast::{JSXChild, JSXElement, JSXExpression};
use oxc::span::{GetSpan, Span};

use super::{
    EditError, Patch, deeper, fail, indentation, lifted, parsed, reindent, starts_line, whole_lines,
};
use crate::IndexedModule;
use crate::provenance::clean_text;

/// What an insertion needs to know of the parent element.
struct Parent<'a> {
    range: Range<usize>,
    name: &'a str,
    /// Between the tags; none for a self-closing element.
    children: Option<Range<usize>>,
    /// The children the JSX runtime receives, in order.
    written: Cow<'a, [Range<usize>]>,
}

impl<'a> Parent<'a> {
    /// Element `element` of `module` as an insertion's parent.
    fn held(module: &'a IndexedModule, element: usize) -> Parent<'a> {
        let ranges = module.ranges(element);
        Parent {
            range: ranges.range.clone(),
            name: &ranges.name,
            children: ranges.children.clone(),
            written: Cow::Borrowed(module.written_children(element)),
        }
    }
}

/// A parent's written children with one of them taken out, read by place without copying.
struct Children<'a> {
    all: &'a [Range<usize>],
    /// The place of the child taken out.
    taken: Option<usize>,
}

impl Children<'_> {
    fn len(&self) -> usize {
        self.all.len() - usize::from(self.taken.is_some())
    }

    fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn get(&self, index: usize) -> &Range<usize> {
        let skip = self.taken.is_some_and(|t| index >= t);
        &self.all[index + usize::from(skip)]
    }
}

fn span(s: Span) -> Range<usize> {
    s.start as usize..s.end as usize
}

fn written_of(element: &JSXElement<'_>) -> Vec<Range<usize>> {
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
        .map(|c| span(c.span()))
        .collect()
}

/// The JSX element of `source` starting at `start`, as an insertion's parent.
fn parent<'a>(path: &str, source: &'a str, start: usize) -> Result<Parent<'a>, EditError> {
    parsed(path, source, |_, semantic| {
        semantic.nodes().iter().find_map(|n| match n.kind() {
            AstKind::JSXElement(e) if e.span.start as usize == start => Some(Parent {
                range: span(e.span),
                name: &source[span(e.opening_element.name.span())],
                children: e
                    .closing_element
                    .as_ref()
                    .map(|c| e.opening_element.span.end as usize..c.span.start as usize),
                written: Cow::Owned(written_of(e)),
            }),
            _ => None,
        })
    })?
    .map_or_else(
        || fail(format!("{path}: no JSX element starts at byte {start}")),
        Ok,
    )
}

/// The children of the JSX element of `source` starting at `start` that the JSX runtime
/// receives (text of whitespace only around a line break left out), each by its range.
pub fn written_children(
    path: &str,
    source: &str,
    start: usize,
) -> Result<Vec<Range<usize>>, EditError> {
    Ok(parent(path, source, start)?.written.into_owned())
}

/// The patch that puts `text` (TSX, its lines after the first indented as it was written
/// on its own) at `index` of `parent`'s written children `written`: before the child at
/// that index, after the last one at the end. A child on a line of its own gives the new
/// one a line of its own at its indentation.
fn place(
    file: &str,
    source: &str,
    parent: &Parent<'_>,
    written: &Children<'_>,
    index: Option<usize>,
    text: &str,
) -> Result<Patch, EditError> {
    let n = written.len();
    let index = index.unwrap_or(n);
    if index > n {
        return fail(format!(
            "{file}: <{}> has {n} children, so there is no place {index}",
            parent.name
        ));
    }
    let indent = indentation(source, parent.range.start);
    let Some(children) = &parent.children else {
        // `<X a />` becomes `<X a>` with the child on a line of its own and `</X>`.
        let close = source[..parent.range.end]
            .rfind("/>")
            .filter(|at| *at > parent.range.start)
            .map_or_else(
                || fail(format!("{file}: <{}> does not close", parent.name)),
                Ok,
            )?;
        let from = source[..close].trim_end().len();
        let child = deeper(source, indent);
        return Ok(Patch::new(
            file,
            from..parent.range.end,
            format!(
                ">\n{child}{}\n{indent}</{}>",
                reindent(text, &child),
                parent.name
            ),
        ));
    };
    if n == 0 {
        let child = deeper(source, indent);
        let range = if source[children.clone()].trim().is_empty() {
            children.clone()
        } else {
            children.end..children.end
        };
        return Ok(Patch::new(
            file,
            range,
            format!("\n{child}{}\n{indent}", reindent(text, &child)),
        ));
    }
    if index < n {
        let at = written.get(index);
        return Ok(if starts_line(source, at.start) {
            let own = indentation(source, at.start);
            Patch::insert(file, at.start, format!("{}\n{own}", reindent(text, own)))
        } else {
            Patch::insert(file, at.start, text)
        });
    }
    let last = written.get(n - 1);
    Ok(if starts_line(source, last.start) {
        let own = indentation(source, last.start);
        Patch::insert(file, last.end, format!("\n{own}{}", reindent(text, own)))
    } else {
        Patch::insert(file, last.end, text)
    })
}

/// Puts `tsx` at `index` of the children of the JSX element of `source` (the module at
/// document path `path`) starting at `parent_start`: before the child the JSX runtime receives
/// at that index, or after the last one when `index` is none or the number of children.
pub fn insert_child(
    path: &str,
    source: &str,
    parent_start: usize,
    index: Option<usize>,
    tsx: &str,
) -> Result<Patch, EditError> {
    let parent = parent(path, source, parent_start)?;
    let written = Children {
        all: &parent.written,
        taken: None,
    };
    place(path, source, &parent, &written, index, tsx.trim())
}

/// Whether the element of `source` starting at `start` is written as a child of an element
/// or a fragment, which is what lets it be taken out or put elsewhere as it is.
///
/// # Errors
///
/// A module that does not parse, and a `start` at which no JSX element starts.
pub fn is_child(path: &str, source: &str, start: usize) -> Result<bool, EditError> {
    parsed(path, source, |_, semantic| {
        let nodes = semantic.nodes();
        nodes.iter().find_map(|n| match n.kind() {
            AstKind::JSXElement(e) if e.span.start as usize == start => Some(matches!(
                nodes.parent_kind(n.id()),
                AstKind::JSXElement(_) | AstKind::JSXFragment(_)
            )),
            _ => None,
        })
    })?
    .map_or_else(
        || fail(format!("{path}: no JSX element starts at byte {start}")),
        Ok,
    )
}

/// Moves the JSX element starting at `start` of `from_source` (the module at `from`) to
/// `index` of the children of the element starting at `parent_start` of `to_source` (the
/// module at `to`, which may be `from`). `index` counts the parent's children as they are
/// once the element is taken out; none puts it last. The element leaves with the lines it
/// stood on alone and arrives at the indentation of its new siblings.
#[allow(clippy::too_many_arguments)]
pub fn move_element(
    from: &str,
    from_source: &str,
    start: usize,
    to: &str,
    to_source: &str,
    parent_start: usize,
    index: Option<usize>,
) -> Result<Vec<Patch>, EditError> {
    if !is_child(from, from_source, start)? {
        return fail(format!(
            "{from}: the element at byte {start} is not written as a child of an element, so it cannot move as it is"
        ));
    }
    let element = parent(from, from_source, start)?.range;
    let parent = parent(to, to_source, parent_start)?;
    moved(from, from_source, element, to, to_source, &parent, index)
}

/// [`move_element`] over held structure indexes, which reads no text again: element
/// `element` of `from` moved to `index` of the children of element `parent` of `to` (which
/// may be `from`). The element is one [`IndexedModule::written_parent`] answers for: written
/// as a child of an element.
///
/// # Errors
///
/// An element not written as a child of an element, a parent inside the element, or an
/// index past the parent's children.
pub fn move_written(
    from: &IndexedModule,
    element: usize,
    to: &IndexedModule,
    parent: usize,
    index: Option<usize>,
) -> Result<Vec<Patch>, EditError> {
    let range = from.ranges(element).range.clone();
    if from.written_parent(element).is_none() {
        return fail(format!(
            "{}: the element at byte {} is not written as a child of an element, so it cannot move as it is",
            from.file, range.start
        ));
    }
    let parent = Parent::held(to, parent);
    moved(
        &from.file, &from.text, range, &to.file, &to.text, &parent, index,
    )
}

/// The patches that move the element at `element` of `from_source` to `index` of `parent`'s
/// children in `to_source`, `index` counted once the element is taken out.
fn moved(
    from: &str,
    from_source: &str,
    element: Range<usize>,
    to: &str,
    to_source: &str,
    parent: &Parent<'_>,
    index: Option<usize>,
) -> Result<Vec<Patch>, EditError> {
    if from == to && element.start <= parent.range.start && parent.range.start < element.end {
        return fail(format!(
            "{from}: an element cannot move into itself or an element inside it"
        ));
    }
    // Children are in source order, so the moving one is found by its start.
    let taken = (from == to)
        .then(|| {
            parent
                .written
                .binary_search_by_key(&element.start, |r| r.start)
                .ok()
                .filter(|at| parent.written[*at] == element)
        })
        .flatten();
    let written = Children {
        all: &parent.written,
        taken,
    };
    if let Some(was) = taken {
        if was == index.unwrap_or(written.len()) {
            // Already at that place.
            return Ok(Vec::new());
        }
        if written.is_empty() {
            return Ok(Vec::new());
        }
    }
    let text = lifted(from_source, &element);
    let insert = place(to, to_source, parent, &written, index, &text)?;
    let remove = Patch::new(from, whole_lines(from_source, &element), "");
    Ok(vec![remove, insert])
}

#[cfg(test)]
mod tests {

    use super::*;
    use crate::edit::support::apply;

    const SLIDE: &str = "export default (\n  <Slide>\n    <Title>Plan</Title>\n    <Shape key=\"a\" />\n    <Box key=\"row\">\n      <Shape key=\"b\" />\n    </Box>\n  </Slide>\n);\n";

    fn start(s: &str, of: &str) -> usize {
        s.find(of).unwrap()
    }

    #[test]
    fn a_child_is_put_at_its_place_on_a_line_of_its_own() {
        let slide = start(SLIDE, "<Slide>");
        let at = |index| {
            apply(
                SLIDE,
                &[insert_child("a.tsx", SLIDE, slide, index, "<Shape key=\"n\" />").unwrap()],
            )
        };
        assert_eq!(
            at(Some(1)),
            SLIDE.replace(
                "    <Shape key=\"a\" />",
                "    <Shape key=\"n\" />\n    <Shape key=\"a\" />"
            )
        );
        assert_eq!(
            at(None),
            SLIDE.replace("    </Box>\n", "    </Box>\n    <Shape key=\"n\" />\n")
        );
        assert_eq!(
            at(Some(0)),
            SLIDE.replace("    <Title>", "    <Shape key=\"n\" />\n    <Title>")
        );
        assert!(insert_child("a.tsx", SLIDE, slide, Some(4), "<P/>").is_err());
        // A self-closing parent gets a closing tag.
        let a = start(SLIDE, "<Shape key=\"a\"");
        assert_eq!(
            apply(
                SLIDE,
                &[insert_child("a.tsx", SLIDE, a, None, "<P>x</P>").unwrap()]
            ),
            SLIDE.replace(
                "<Shape key=\"a\" />",
                "<Shape key=\"a\">\n      <P>x</P>\n    </Shape>"
            )
        );
        // A child written inline stays inline.
        let inline = "<P><R>a</R></P>";
        assert_eq!(
            apply(
                inline,
                &[insert_child("a.tsx", inline, 0, Some(0), "<R>b</R>").unwrap()]
            ),
            "<P><R>b</R><R>a</R></P>"
        );
    }

    #[test]
    fn an_element_moves_with_its_lines_and_takes_its_new_indentation() {
        let a = start(SLIDE, "<Shape key=\"a\"");
        let row = start(SLIDE, "<Box key");
        let moved = apply(
            SLIDE,
            &move_element("a.tsx", SLIDE, a, "a.tsx", SLIDE, row, Some(0)).unwrap(),
        );
        assert_eq!(
            moved,
            "export default (\n  <Slide>\n    <Title>Plan</Title>\n    <Box key=\"row\">\n      <Shape key=\"a\" />\n      <Shape key=\"b\" />\n    </Box>\n  </Slide>\n);\n"
        );
        // Out of the box to the page's end, a block of lines keeping its shape.
        let b = start(SLIDE, "<Box key");
        let slide = start(SLIDE, "<Slide>");
        let moved = apply(
            SLIDE,
            &move_element("a.tsx", SLIDE, b, "a.tsx", SLIDE, slide, Some(0)).unwrap(),
        );
        assert_eq!(
            moved,
            "export default (\n  <Slide>\n    <Box key=\"row\">\n      <Shape key=\"b\" />\n    </Box>\n    <Title>Plan</Title>\n    <Shape key=\"a\" />\n  </Slide>\n);\n"
        );
        // Within one parent the index counts the children once it is taken out.
        let title = start(SLIDE, "<Title>");
        let moved = apply(
            SLIDE,
            &move_element("a.tsx", SLIDE, title, "a.tsx", SLIDE, slide, None).unwrap(),
        );
        assert_eq!(
            moved,
            "export default (\n  <Slide>\n    <Shape key=\"a\" />\n    <Box key=\"row\">\n      <Shape key=\"b\" />\n    </Box>\n    <Title>Plan</Title>\n  </Slide>\n);\n"
        );
        assert_eq!(
            move_element("a.tsx", SLIDE, title, "a.tsx", SLIDE, slide, Some(0)).unwrap(),
            Vec::new()
        );
        assert!(move_element("a.tsx", SLIDE, row, "a.tsx", SLIDE, row, None).is_err());
        let cond = "<A>{c && <B />}<C /></A>";
        assert!(
            move_element(
                "a.tsx",
                cond,
                cond.find("<B").unwrap(),
                "a.tsx",
                cond,
                0,
                None
            )
            .is_err()
        );
    }
}

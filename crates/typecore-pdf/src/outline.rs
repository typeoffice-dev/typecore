//! The document's bookmarks: the outline tree a reader shows beside the
//! pages.
//!
//! Nothing here reads a name out of a slide. A page states the title it
//! takes and the section it belongs to, and the caller, which has the
//! presentation model this crate does not, resolves a section's id to the
//! name a reader should see. An outline entry naming the wrong run would
//! be the same defect as extracting the wrong text, and a text layer
//! names no run as the title, so there is nothing here to guess from.
//!
//! The shape: consecutive pages naming one section become one entry with
//! those pages under it; a page naming no section sits at the top level;
//! a notes page nests under the page before it. Every entry is written
//! open, so the panel shows the pages without a click.

use pdf_writer::{Finish, Ref, TextStr};

use crate::writer::Writer;

/// What one written page contributes to the outline.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Bookmark<'a> {
    /// The name the page takes, or `None` for a page that takes none and
    /// therefore gets no entry of its own.
    pub(crate) title: Option<&'a str>,
    /// The section the page belongs to, by name.
    pub(crate) section: Option<&'a str>,
    /// Whether the page carries speaker notes rather than a slide.
    pub(crate) notes: bool,
    /// The page object the entry points at. Several pages share one when
    /// a handout sheet carries them.
    pub(crate) dest: Ref,
}

/// One entry of the tree before its object number is assigned.
struct Node<'a> {
    title: &'a str,
    dest: Ref,
    children: Vec<Node<'a>>,
}

impl<'a> Node<'a> {
    fn leaf(title: &'a str, dest: Ref) -> Self {
        Self {
            title,
            dest,
            children: Vec::new(),
        }
    }
}

/// The tree the pages describe, in page order.
fn build<'a>(marks: &[Bookmark<'a>]) -> Vec<Node<'a>> {
    let mut roots: Vec<Node<'a>> = Vec::new();
    // The open section's name and where its entry sits among the roots.
    let mut section: Option<(&'a str, usize)> = None;
    // Where the last page's own entry sits: the section holding it, if
    // any, and its place at that level. A notes page nests there.
    let mut last: Option<(Option<usize>, usize)> = None;

    for mark in marks {
        if mark.notes {
            let Some(title) = mark.title else {
                continue;
            };
            if let Some((parent, index)) = last {
                let level = match parent {
                    Some(at) => &mut roots[at].children,
                    None => &mut roots,
                };
                level[index].children.push(Node::leaf(title, mark.dest));
                continue;
            }
            // Nothing before it to nest under, so it stands on its own.
        }

        // A section the page does not name closes the open one; a
        // different name opens a new entry at the page that starts it.
        match mark.section {
            Some(name) => {
                if section.map(|(open, _)| open) != Some(name) {
                    roots.push(Node::leaf(name, mark.dest));
                    section = Some((name, roots.len() - 1));
                }
            }
            None => section = None,
        }

        let Some(title) = mark.title else {
            continue;
        };
        if let Some((_, at)) = section {
            roots[at].children.push(Node::leaf(title, mark.dest));
            last = Some((Some(at), roots[at].children.len() - 1));
        } else {
            roots.push(Node::leaf(title, mark.dest));
            last = Some((None, roots.len() - 1));
        }
    }
    roots
}

/// One entry with its object number.
struct Placed<'a> {
    id: Ref,
    title: &'a str,
    dest: Ref,
    children: Vec<Placed<'a>>,
}

/// Take an object number for every entry, depth first in reading order,
/// so the file's numbering follows the tree the reader walks.
fn allocate<'a>(writer: &mut Writer, nodes: Vec<Node<'a>>) -> Vec<Placed<'a>> {
    nodes
        .into_iter()
        .map(|node| {
            let id = writer.alloc();
            let children = allocate(writer, node.children);
            Placed {
                id,
                title: node.title,
                dest: node.dest,
                children,
            }
        })
        .collect()
}

/// How many entries a reader sees under `level` with everything open.
fn visible(level: &[Placed<'_>]) -> usize {
    level.iter().map(|item| 1 + visible(&item.children)).sum()
}

/// Write one level of the tree, then each of its entries' children.
fn write_level(writer: &mut Writer, parent: Ref, level: &[Placed<'_>]) {
    for (index, item) in level.iter().enumerate() {
        let mut entry = writer.pdf.outline_item(item.id);
        entry.parent(parent).title(TextStr(item.title));
        if index > 0 {
            entry.prev(level[index - 1].id);
        }
        if let Some(next) = level.get(index + 1) {
            entry.next(next.id);
        }
        if let (Some(first), Some(last)) = (item.children.first(), item.children.last()) {
            entry.first(first.id);
            entry.last(last.id);
            // Positive, so the entry is open and its pages show.
            entry.count(i32::try_from(visible(&item.children)).unwrap_or(i32::MAX));
        }
        entry.dest().page(item.dest).fit();
        entry.finish();
        write_level(writer, item.id, &item.children);
    }
}

/// Write the document's outline, or answer `None` when no page named a
/// title or a section and there is nothing to show.
pub(crate) fn write_outline(writer: &mut Writer, marks: &[Bookmark<'_>]) -> Option<Ref> {
    let roots = build(marks);
    if roots.is_empty() {
        return None;
    }
    let outline_id = writer.alloc();
    let placed = allocate(writer, roots);

    let mut outline = writer.pdf.outline(outline_id);
    if let (Some(first), Some(last)) = (placed.first(), placed.last()) {
        outline.first(first.id);
        outline.last(last.id);
    }
    outline.count(i32::try_from(visible(&placed)).unwrap_or(i32::MAX));
    outline.finish();

    write_level(writer, outline_id, &placed);
    Some(outline_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mark<'a>(
        title: Option<&'a str>,
        section: Option<&'a str>,
        notes: bool,
        dest: i32,
    ) -> Bookmark<'a> {
        Bookmark {
            title,
            section,
            notes,
            dest: Ref::new(dest),
        }
    }

    fn shape(nodes: &[Node<'_>]) -> Vec<(String, Vec<String>)> {
        nodes
            .iter()
            .map(|node| {
                (
                    node.title.to_string(),
                    node.children
                        .iter()
                        .map(|child| {
                            let grandchildren: Vec<&str> =
                                child.children.iter().map(|n| n.title).collect();
                            if grandchildren.is_empty() {
                                child.title.to_string()
                            } else {
                                format!("{}({})", child.title, grandchildren.join(","))
                            }
                        })
                        .collect(),
                )
            })
            .collect()
    }

    #[test]
    fn consecutive_pages_of_one_section_become_one_entry() {
        let marks = [
            mark(Some("Cover"), None, false, 1),
            mark(Some("One"), Some("Body"), false, 2),
            mark(Some("Two"), Some("Body"), false, 3),
            mark(Some("Three"), Some("Close"), false, 4),
            mark(Some("Loose"), None, false, 5),
        ];
        assert_eq!(
            shape(&build(&marks)),
            vec![
                ("Cover".to_string(), vec![]),
                (
                    "Body".to_string(),
                    vec!["One".to_string(), "Two".to_string()]
                ),
                ("Close".to_string(), vec!["Three".to_string()]),
                ("Loose".to_string(), vec![]),
            ]
        );
    }

    #[test]
    fn a_section_opening_again_is_a_second_entry() {
        let marks = [
            mark(Some("One"), Some("Body"), false, 1),
            mark(Some("Two"), Some("Other"), false, 2),
            mark(Some("Three"), Some("Body"), false, 3),
        ];
        let built = build(&marks);
        assert_eq!(built.len(), 3, "{:?}", shape(&built));
        assert_eq!(built[0].title, "Body");
        assert_eq!(built[2].title, "Body");
    }

    #[test]
    fn a_notes_page_nests_under_the_page_before_it() {
        let marks = [
            mark(Some("One"), Some("Body"), false, 1),
            mark(Some("Notes"), Some("Body"), true, 2),
            mark(Some("Loose"), None, false, 3),
            mark(Some("Notes"), None, true, 4),
        ];
        assert_eq!(
            shape(&build(&marks)),
            vec![
                ("Body".to_string(), vec!["One(Notes)".to_string()]),
                ("Loose".to_string(), vec!["Notes".to_string()]),
            ]
        );
    }

    #[test]
    fn a_page_naming_nothing_adds_nothing() {
        let marks = [
            mark(None, None, false, 1),
            mark(None, None, true, 2),
            mark(None, None, false, 3),
        ];
        assert!(build(&marks).is_empty());
    }

    #[test]
    fn an_untitled_page_still_opens_its_section() {
        let marks = [
            mark(None, Some("Body"), false, 1),
            mark(Some("Two"), Some("Body"), false, 2),
        ];
        let built = build(&marks);
        assert_eq!(built.len(), 1);
        assert_eq!(built[0].title, "Body");
        assert_eq!(
            built[0].dest,
            Ref::new(1),
            "the section starts where it starts"
        );
        assert_eq!(built[0].children.len(), 1);
    }
}

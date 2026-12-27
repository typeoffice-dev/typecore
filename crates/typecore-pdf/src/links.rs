//! Links: an annotation over what a linked group or glyph run draws.
//!
//! A URL, a file and another document are URI actions with the path the
//! document states. A move between units is a go-to to the page its unit
//! became (unit `n` is the `n`th page given), the next or the previous page,
//! or the first or the last; a named place is a go-to to the page holding
//! it.
//! The end of the presentation, the unit last viewed and a move only the
//! product's viewer runs (a custom show) write no annotation: a PDF has no
//! presentation to end, no history of units viewed and no custom show, and
//! no action that ends a presentation or closes the document. An action to
//! run (a program, a macro, an OLE verb) never reaches this module. ISO
//! 32000 standardises four named actions (`NextPage`, `PrevPage`,
//! `FirstPage`, `LastPage`), all page moves; any other name is the viewer's
//! own and a conforming reader may ignore it, so writing one would make the
//! link work in one viewer and do nothing in the next. A go-to the last
//! page would be a different jump from the one the deck states. The
//! rectangle is the box what the link's items draw covers on the page, with the shape's own where
//! the shape paints nothing (`Group::link_area`; PowerPoint 16.114 writes the same boxes), which is
//! what a reader's pointer is tested against.

use pdf_writer::types::{ActionType, AnnotationType};
use pdf_writer::{Finish, Rect, Ref, Str};
use typecore_draw::{Jump, Link};

use crate::page::PT_PER_PX;
use crate::writer::Writer;

/// A link and the box it covers, in the page's px.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PlacedLink {
    pub(crate) area: typecore_draw::Rect,
    pub(crate) link: Link,
}

/// The page `jump` goes to from page `page_no` (1-based) of `pages`.
fn target(jump: Jump, page_no: usize, pages: &[Ref]) -> Option<Ref> {
    let index = match jump {
        Jump::Part(n) => usize::try_from(n.get()).ok()?.checked_sub(1)?,
        Jump::Next => page_no,
        Jump::Previous => page_no.checked_sub(2)?,
        Jump::First => 0,
        Jump::Last => pages.len().checked_sub(1)?,
        // No page and no portable action ends a presentation, keeps a
        // history or plays a custom show (the module states why), so these
        // go nowhere.
        Jump::End | Jump::LastViewed | Jump::Product { .. } => return None,
    };
    pages.get(index).copied()
}

/// The page of `pages` holding the named place `name`, where `anchors[i]`
/// are the places page `i` holds.
fn place(name: &str, pages: &[Ref], anchors: &[&[&str]]) -> Option<Ref> {
    let index = anchors.iter().position(|held| held.contains(&name))?;
    pages.get(index).copied()
}

/// Write each of `links` as a link annotation of page `page_no`, `height_pt`
/// tall, and return the annotations in order. `anchors[i]` are the named
/// places page `i` of `pages` holds.
pub(crate) fn write_links(
    writer: &mut Writer,
    links: &[PlacedLink],
    page_no: usize,
    pages: &[Ref],
    anchors: &[&[&str]],
    height_pt: f32,
) -> Vec<Ref> {
    let mut out = Vec::new();
    for placed in links {
        let destination = match &placed.link {
            Link::Url(_) | Link::File(_) | Link::Document { .. } => None,
            Link::Internal(jump) => match target(*jump, page_no, pages) {
                Some(page) => Some(page),
                None => continue,
            },
            Link::Anchor(name) => match place(name, pages, anchors) {
                Some(page) => Some(page),
                None => continue,
            },
            Link::Run(_) => continue,
        };
        let a = placed.area;
        let (k, h) = (PT_PER_PX, f64::from(height_pt));
        let rect = Rect::new(
            (a.x * k) as f32,
            (h - a.bottom() * k) as f32,
            (a.right() * k) as f32,
            (h - a.y * k) as f32,
        );
        let id = writer.alloc();
        let mut annotation = writer.pdf.annotation(id);
        annotation
            .subtype(AnnotationType::Link)
            .rect(rect)
            .border(0.0, 0.0, 0.0, None);
        match (&placed.link, destination) {
            (Link::Url(url) | Link::File(url) | Link::Document { path: url, .. }, _) => {
                annotation
                    .action()
                    .action_type(ActionType::Uri)
                    .uri(Str(url.as_bytes()));
            }
            (Link::Internal(_) | Link::Anchor(_), Some(page)) => {
                annotation
                    .action()
                    .action_type(ActionType::GoTo)
                    .destination()
                    .page(page)
                    .fit();
            }
            (Link::Internal(_) | Link::Anchor(_), None) | (Link::Run(_), _) => {}
        }
        annotation.finish();
        out.push(id);
    }
    out
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU32;

    use super::*;

    #[test]
    fn a_jump_names_the_page_it_goes_to_and_the_end_of_the_show_none() {
        let pages = [Ref::new(10), Ref::new(11), Ref::new(12)];
        let at = |jump: Jump, page_no| target(jump, page_no, &pages);
        let number = |n| Jump::Part(NonZeroU32::new(n).expect("non-zero"));
        assert_eq!(at(number(3), 1), Some(Ref::new(12)));
        assert_eq!(at(number(4), 1), None);
        assert_eq!(at(Jump::Next, 2), Some(Ref::new(12)));
        assert_eq!(at(Jump::Next, 3), None);
        assert_eq!(at(Jump::Previous, 1), None);
        assert_eq!(at(Jump::Previous, 2), Some(Ref::new(10)));
        assert_eq!(at(Jump::Last, 1), Some(Ref::new(12)));
        assert_eq!(at(Jump::End, 1), None);
        assert_eq!(at(Jump::LastViewed, 2), None);
        let show = Jump::Product {
            kind: "custom-show",
            id: 0,
            back: true,
        };
        assert_eq!(at(show, 2), None);
    }

    #[test]
    fn a_move_to_a_named_place_goes_to_the_page_holding_it() {
        let pages = [Ref::new(10), Ref::new(11), Ref::new(12)];
        let anchors: [&[&str]; 3] = [&["intro"], &[], &["results", "table-2"]];
        let to = |name: &str| place(name, &pages, &anchors);
        assert_eq!(to("table-2"), Some(Ref::new(12)));
        assert_eq!(to("intro"), Some(Ref::new(10)));
        assert_eq!(to("nowhere"), None);
    }
}

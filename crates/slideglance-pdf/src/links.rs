//! Links: an annotation over what a linked group or glyph run draws.
//!
//! A URL is a URI action. A slide jump is a go-to to the page that slide
//! became, the next or the previous page, or the first or the last. The
//! end of the show writes no annotation: it has no page to go to, and PDF
//! has no action that ends a presentation or closes the document. ISO
//! 32000 standardises four named actions (`NextPage`, `PrevPage`,
//! `FirstPage`, `LastPage`), all page moves; any other name is the viewer's
//! own and a conforming reader may ignore it, so writing one would make the
//! link work in one viewer and do nothing in the next. A go-to the last
//! page would be a different jump from the one the deck states. The
//! rectangle is the box what the link's items draw covers on the page,
//! which is what a reader's pointer is tested against.

use pdf_writer::types::{ActionType, AnnotationType};
use pdf_writer::{Finish, Rect, Ref, Str};
use slideglance_draw::{Link, SlideJump};

use crate::page::PT_PER_PX;
use crate::writer::Writer;

/// A link and the box it covers, in the page's px.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PlacedLink {
    pub(crate) area: slideglance_draw::Rect,
    pub(crate) link: Link,
}

/// The page `jump` goes to from page `page_no` (1-based) of `pages`.
fn target(jump: SlideJump, page_no: usize, pages: &[Ref]) -> Option<Ref> {
    let index = match jump {
        SlideJump::Number(n) => usize::try_from(n.get()).ok()?.checked_sub(1)?,
        SlideJump::Next => page_no,
        SlideJump::Previous => page_no.checked_sub(2)?,
        SlideJump::First => 0,
        SlideJump::Last => pages.len().checked_sub(1)?,
        // No page and no portable action ends a show (the module states
        // why), so the end of the show goes nowhere.
        SlideJump::EndShow => return None,
    };
    pages.get(index).copied()
}

/// Write each of `links` as a link annotation of page `page_no`, `height_pt`
/// tall, and return the annotations in order.
pub(crate) fn write_links(
    writer: &mut Writer,
    links: &[PlacedLink],
    page_no: usize,
    pages: &[Ref],
    height_pt: f32,
) -> Vec<Ref> {
    let mut out = Vec::new();
    for placed in links {
        let destination = match &placed.link {
            Link::Url(_) => None,
            Link::Slide(jump) => match target(*jump, page_no, pages) {
                Some(page) => Some(page),
                None => continue,
            },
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
            (Link::Url(url), _) => {
                annotation
                    .action()
                    .action_type(ActionType::Uri)
                    .uri(Str(url.as_bytes()));
            }
            (Link::Slide(_), Some(page)) => {
                annotation
                    .action()
                    .action_type(ActionType::GoTo)
                    .destination()
                    .page(page)
                    .fit();
            }
            (Link::Slide(_), None) => {}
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
        let number = |n| SlideJump::Number(NonZeroU32::new(n).expect("non-zero"));
        assert_eq!(target(number(3), 1, &pages), Some(Ref::new(12)));
        assert_eq!(target(number(4), 1, &pages), None);
        assert_eq!(target(SlideJump::Next, 2, &pages), Some(Ref::new(12)));
        assert_eq!(target(SlideJump::Next, 3, &pages), None);
        assert_eq!(target(SlideJump::Previous, 1, &pages), None);
        assert_eq!(target(SlideJump::Previous, 2, &pages), Some(Ref::new(10)));
        assert_eq!(target(SlideJump::Last, 1, &pages), Some(Ref::new(12)));
        assert_eq!(target(SlideJump::EndShow, 1, &pages), None);
    }
}

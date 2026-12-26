//! The view whose pages are the sheets of a print.
//!
//! AppKit divides a view that names no pages by the area the printer can print, whatever margins
//! the app sets: a sheet then holds less than a page of the document, and each page starts
//! further from its sheet. This view names its pages itself, one for a sheet, and has each drawn
//! from the sheet's own corner. What a page draws where the printer cannot print is left out by
//! the printer.
//!
//! The three calls are methods AppKit looks up on the view, so the class is declared here, in a
//! module of its own that may use `unsafe`.

use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::NSView;
use objc2_foundation::{NSInteger, NSPoint, NSRange, NSRangePointer, NSRect, NSSize};

/// The sheets of a print: their size and how many there are.
pub(super) struct Pages {
    sheet: NSSize,
    count: usize,
}

define_class!(
    // SAFETY: NSView asks nothing of a class below it that this one leaves out (it overrides no
    // initializer and no drawing), and the class implements no `Drop`.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Pages]
    pub(super) struct Sheets;

    impl Sheets {
        /// The view knows its pages: the first is 1.
        // SAFETY: the selector, its argument and its answer are those NSView declares.
        #[unsafe(method(knowsPageRange:))]
        fn knows_page_range(&self, range: NSRangePointer) -> bool {
            // SAFETY: AppKit passes the address of a range to fill in, or null.
            let asked = unsafe { range.as_mut() };
            let known = asked.map(|range| *range = NSRange::new(1, self.ivars().count));
            known.is_some()
        }

        /// The part of the view that is the sheet `page`.
        // SAFETY: the selector, its argument and its answer are those NSView declares.
        #[unsafe(method(rectForPage:))]
        fn rect_for_page(&self, page: NSInteger) -> NSRect {
            self.sheet_at(usize::try_from(page).unwrap_or_default())
        }

        /// A page starts at the corner of its sheet.
        // SAFETY: the selector, its argument and its answer are those NSView declares.
        #[unsafe(method(locationOfPrintRect:))]
        fn location_of_print_rect(&self, _rect: NSRect) -> NSPoint {
            NSPoint::new(0.0, 0.0)
        }
    }
);

impl Sheets {
    /// A view of `count` sheets of the size `sheet`, one under the other.
    pub(super) fn new(sheet: NSSize, count: usize, mtm: MainThreadMarker) -> Retained<Self> {
        let all = NSSize::new(sheet.width, sheet.height * count as f64);
        let this = Self::alloc(mtm).set_ivars(Pages { sheet, count });
        // SAFETY: `initWithFrame:` is NSView's designated initializer and takes a rectangle.
        unsafe { msg_send![super(this), initWithFrame: NSRect::new(NSPoint::new(0.0, 0.0), all)] }
    }

    /// Where the sheet `page`, counted from 1, stands in the view: the view's own zero is at its
    /// foot and the first sheet on top. Nothing for a page there is not.
    pub(super) fn sheet_at(&self, page: usize) -> NSRect {
        let Pages { sheet, count } = self.ivars();
        if page < 1 || page > *count {
            return NSRect::ZERO;
        }
        let from = sheet.height * (count - page) as f64;
        NSRect::new(NSPoint::new(0.0, from), *sheet)
    }
}

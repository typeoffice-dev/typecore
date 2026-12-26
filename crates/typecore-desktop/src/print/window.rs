//! AppKit's print window over the pages of a PDF.
//!
//! Each page is a picture view that holds the PDF's page, which AppKit draws into the printer as
//! the PDF does. The views stand one under the other in a view as high as all of them, so the
//! system's own division of a view into sheets gives each page a sheet of its own. Every call is
//! one of the safe ones of AppKit's binding.

use objc2::rc::Retained;
use objc2::{AnyThread, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSImage, NSImageScaling, NSImageView, NSPDFImageRep, NSPaperOrientation, NSPrintInfo,
    NSPrintOperation, NSPrintingPaginationMode, NSView,
};
use objc2_foundation::{NSCopying, NSData, NSPoint, NSRect, NSSize, NSString};
use typecore_apphost::print::{PrintDocument, Printed};

/// Shows the print window over `document` and returns once the person printed or cancelled.
pub(super) fn show(document: &PrintDocument) -> Printed {
    let Some(operation) = MainThreadMarker::new().and_then(|mtm| operation(document, mtm)) else {
        return Printed::Failed;
    };
    // It answers whether the document was printed, which the person decided in the window.
    operation.runOperation();
    Printed::Shown
}

/// What prints `document`, a sheet of the pages' own size for each of them; `None` when its
/// bytes hold no page.
pub(super) fn operation(
    document: &PrintDocument,
    mtm: MainThreadMarker,
) -> Option<Retained<NSPrintOperation>> {
    let pages = NSPDFImageRep::imageRepWithData(&NSData::with_bytes(&document.pdf))?;
    let count = pages.pageCount();
    let page = pages.bounds().size;
    if count < 1 || page.width <= 0.0 || page.height <= 0.0 {
        return None;
    }

    let info = NSPrintInfo::sharedPrintInfo().copy();
    info.setPaperSize(page);
    info.setOrientation(match page.width > page.height {
        true => NSPaperOrientation::Landscape,
        false => NSPaperOrientation::Portrait,
    });
    info.setLeftMargin(0.0);
    info.setRightMargin(0.0);
    info.setTopMargin(0.0);
    info.setBottomMargin(0.0);
    info.setScalingFactor(1.0);
    info.setHorizontallyCentered(false);
    info.setVerticallyCentered(false);
    info.setHorizontalPagination(NSPrintingPaginationMode::Clip);
    info.setVerticalPagination(NSPrintingPaginationMode::Automatic);

    // The system may round the paper: the views follow the sheet it gives.
    let sheet = info.paperSize();
    let all = NSView::initWithFrame(
        NSView::alloc(mtm),
        area(0.0, sheet.width, sheet.height * count as f64),
    );
    for index in 0..count {
        let held = pages.copy();
        held.setCurrentPage(index);
        let picture = NSImage::initWithSize(NSImage::alloc(), sheet);
        picture.addRepresentation(&held);
        let shown = NSImageView::imageViewWithImage(&picture, mtm);
        shown.setImageScaling(NSImageScaling::ScaleAxesIndependently);
        // The view's own zero is at its foot: the first page stands on top.
        let from = sheet.height * (count - 1 - index) as f64;
        shown.setFrame(area(from, sheet.width, sheet.height));
        all.addSubview(&shown);
    }
    let operation = NSPrintOperation::printOperationWithView_printInfo(&all, &info);
    operation.setJobTitle(Some(&NSString::from_str(&document.title)));
    Some(operation)
}

/// The rectangle at the left edge, `from` up, as wide and high as given.
fn area(from: f64, width: f64, height: f64) -> NSRect {
    NSRect::new(NSPoint::new(0.0, from), NSSize::new(width, height))
}

//! A print on macOS gives each page of the document a sheet of its own, at its own place, whatever
//! the area the printer can print.
//!
//! The operation behind the print window runs here without it and writes its sheets to a file.
//! AppKit prints on the process's first thread alone, so the trials run there one after the other.
//! Pages that AppKit divides by the printable area come out wrong only with a printer that leaves
//! the paper's edges blank, as the system's own values without a printer do.

#[cfg(target_os = "macos")]
#[path = "../src/print/sheets.rs"]
#[allow(unsafe_code)]
mod sheets;
#[cfg(target_os = "macos")]
#[path = "../src/print/window.rs"]
#[expect(dead_code, reason = "the window itself needs a person")]
mod window;

#[cfg(target_os = "macos")]
fn main() {
    use libtest_mimic::Arguments;

    let mut args = Arguments::from_args();
    args.test_threads = Some(1);
    libtest_mimic::run(&args, macos::trials()).exit();
}

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
mod macos {
    use std::path::Path;
    use std::sync::Arc;

    use libtest_mimic::{Failed, Trial};
    use objc2::rc::Retained;
    use objc2::{AnyThread, MainThreadMarker};
    use objc2_app_kit::{
        NSApplication, NSBitmapImageRep, NSImage, NSPDFImageRep, NSPrintInfo, NSPrintJobSavingURL,
        NSPrintSaveJob,
    };
    use objc2_foundation::{NSData, NSString, NSURL};
    use pdf_writer::{Content, Finish, Pdf, Rect, Ref};
    use typecore_apphost::print::PrintDocument;

    use super::window;

    /// The paper of each trial, in points: its name, its size and the pages printed on it.
    const PAPERS: [(&str, f32, f32, usize); 4] = [
        ("a4_wide", 842.0, 595.0, 5),
        ("a4_upright", 595.0, 842.0, 1),
        ("a3_upright", 842.0, 1191.0, 5),
        ("a3_wide", 1191.0, 842.0, 2),
    ];

    /// How far from each edge of its page the frame of a page stands, in points.
    const FRAME: f32 = 30.0;

    pub(super) fn trials() -> Vec<Trial> {
        PAPERS
            .into_iter()
            .map(|(name, width, height, count)| {
                Trial::test(format!("each_page_has_its_own_sheet_{name}"), move || {
                    each_page_has_its_own_sheet(width, height, count)
                })
            })
            .collect()
    }

    fn each_page_has_its_own_sheet(width: f32, height: f32, count: usize) -> Result<(), Failed> {
        let mtm = MainThreadMarker::new().ok_or("the trial is not on the first thread")?;
        NSApplication::sharedApplication(mtm);

        let folder = tempfile::tempdir()?;
        let file = folder.path().join("sheets.pdf");
        let document = PrintDocument {
            title: "Report".into(),
            file_name: "Report.pdf".into(),
            pdf: Arc::from(pages(width, height, count)),
        };
        let operation = window::operation(&document, mtm).ok_or("no operation")?;
        save_to(&operation.printInfo(), &file)?;
        operation.setShowsPrintPanel(false);
        operation.setShowsProgressPanel(false);
        assert!(operation.runOperation(), "nothing was printed");

        let sheets = NSData::with_bytes(&std::fs::read(&file)?);
        let sheets = NSPDFImageRep::imageRepWithData(&sheets).ok_or("no PDF was written")?;
        assert_eq!(sheets.pageCount(), isize::try_from(count)?, "sheets");
        for index in 0..count {
            sheets.setCurrentPage(isize::try_from(index)?);
            let size = sheets.bounds().size;
            assert_eq!((size.width, size.height), (width.into(), height.into()));
            let sheet = Sheet::read(&sheets)?;
            assert_eq!(sheet.edges(), [30, 30, 30, 30], "sheet {}", index + 1);
            assert_eq!(sheet.marks(), index + 1, "the page on sheet {}", index + 1);
        }
        Ok(())
    }

    /// Has the operation `info` belongs to write its sheets to `file` instead of a printer.
    #[allow(unsafe_code)]
    fn save_to(info: &NSPrintInfo, file: &Path) -> Result<(), Failed> {
        let path = NSString::from_str(file.to_str().ok_or("a path that is no text")?);
        // SAFETY: both are constants of AppKit; the dictionary holds a URL under the key that
        // names where a saved job goes.
        unsafe {
            info.setJobDisposition(NSPrintSaveJob);
            info.dictionary()
                .insert(NSPrintJobSavingURL, &NSURL::fileURLWithPath(&path));
        }
        Ok(())
    }

    /// `count` pages of `width` by `height` points: a frame [`FRAME`] inside the page's edges, and
    /// as many squares on the page's middle line as its number.
    fn pages(width: f32, height: f32, count: usize) -> Vec<u8> {
        let mut pdf = Pdf::new();
        let id = |n: usize| Ref::new(i32::try_from(n).expect("few pages"));
        let tree = id(2);
        pdf.catalog(id(1)).pages(tree);
        pdf.pages(tree)
            .kids((0..count).map(|n| id(3 + 2 * n)))
            .count(i32::try_from(count).expect("few pages"));
        for n in 0..count {
            let mut page = pdf.page(id(3 + 2 * n));
            page.media_box(Rect::new(0.0, 0.0, width, height));
            page.parent(tree).contents(id(4 + 2 * n));
            page.finish();
            let mut content = Content::new();
            // The line lies inside the frame, so its outer side is the edge read.
            let line = 2.0;
            let inside = FRAME + line / 2.0;
            content.set_line_width(line);
            content.rect(inside, inside, width - 2.0 * inside, height - 2.0 * inside);
            content.stroke();
            for k in 0..=n {
                content.rect(60.0 + 40.0 * k as f32, height / 2.0 - 10.0, 20.0, 20.0);
            }
            content.fill_nonzero();
            pdf.stream(id(4 + 2 * n), &content.finish());
        }
        pdf.finish()
    }

    /// A sheet drawn, a pixel or more for a point.
    struct Sheet {
        drawn: Retained<NSBitmapImageRep>,
        /// Pixels for a point.
        scale: f64,
        width: f64,
        height: f64,
    }

    impl Sheet {
        fn read(sheets: &NSPDFImageRep) -> Result<Sheet, Failed> {
            let size = sheets.bounds().size;
            let picture = NSImage::initWithSize(NSImage::alloc(), size);
            picture.addRepresentation(sheets);
            let drawn = picture
                .TIFFRepresentation()
                .and_then(|data| NSBitmapImageRep::imageRepWithData(&data))
                .ok_or("the sheet was not drawn")?;
            Ok(Sheet {
                scale: drawn.pixelsWide() as f64 / size.width,
                drawn,
                width: size.width,
                height: size.height,
            })
        }

        /// Whether something dark is drawn at a point, counted from the sheet's top left corner.
        fn dark(&self, x: f64, y: f64) -> bool {
            let at = |v: f64| ((v + 0.5) * self.scale) as isize;
            self.drawn.colorAtX_y(at(x), at(y)).is_some_and(|colour| {
                let light =
                    colour.redComponent() + colour.greenComponent() + colour.blueComponent();
                colour.alphaComponent() > 0.5 && light < 1.5
            })
        }

        /// How far the first dark point stands from the left, top, right and bottom edge, along
        /// lines that cross the frame and no square.
        fn edges(&self) -> [usize; 4] {
            let (width, height) = (self.width as usize, self.height as usize);
            let (across, down) = (height as f64 / 4.0, 45.0);
            let row = |x: usize| self.dark(x as f64, across);
            let column = |y: usize| self.dark(down, y as f64);
            let first = |found: Option<usize>, of: usize| found.unwrap_or(of);
            [
                first((0..width).find(|x| row(*x)), width),
                first((0..height).find(|y| column(*y)), height),
                first((0..width).find(|x| row(width - 1 - x)), width),
                first((0..height).find(|y| column(height - 1 - y)), height),
            ]
        }

        /// The squares on the sheet's middle line.
        fn marks(&self) -> usize {
            let y = self.height / 2.0;
            let inside = 45..self.width as usize - 45;
            let dark: Vec<bool> = inside.map(|x| self.dark(x as f64, y)).collect();
            dark.windows(2).filter(|pair| !pair[0] && pair[1]).count()
        }
    }
}

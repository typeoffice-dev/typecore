//! Handout sheets: the slides placed on paper rather than each given a
//! page of its own.
//!
//! A slide becomes a form XObject at its own size in points and a sheet
//! names it once, scaled to fit its cell and centred in it, so a handout
//! carries the same drawing the slide page would have carried, invisible
//! text included, and never a second rendering of it.
//!
//! The layouts are PowerPoint's: two and six down a portrait sheet, four
//! on a landscape one, and three down the left of a portrait sheet with
//! ruled lines beside each. The blank right-hand column of the three-up
//! layout is what the lines are for, and a three-up sheet without them is
//! slides down one side and an empty half with no purpose.

use pdf_writer::{Content, Finish, Name, Rect, Ref};
use slideglance_draw::Affine;

use crate::page::Canvas;
use crate::writer::Writer;
use crate::{Handout, HandoutSlots};

/// The margin round a sheet, in points: half an inch, which is what a
/// printer's unprintable edge asks for and what PowerPoint leaves.
const MARGIN_PT: f32 = 36.0;

/// The gap between two cells of a sheet, in points.
const GUTTER_PT: f32 = 18.0;

/// The width of the frame round a placed slide and of a ruled line, in
/// points. A hairline, because a white slide on white paper has no edge
/// of its own.
const HAIRLINE_PT: f32 = 0.5;

/// The gray a frame and a ruled line are drawn in: dark enough to see,
/// light enough not to read as part of the slide.
const RULE_GRAY: f32 = 0.6;

/// The share of a three-up sheet's content width the slides take, the
/// rest going to the lines beside them.
const THREE_UP_SLIDE_SHARE: f32 = 0.45;

/// The step between two ruled lines, in points: a quarter of an inch,
/// which is the ruling of lined paper.
const RULE_STEP_PT: f32 = 18.0;

/// One cell of a sheet, in the page's own points with the origin at the
/// bottom left.
#[derive(Debug, Clone, Copy)]
struct Cell {
    left: f32,
    bottom: f32,
    width: f32,
    height: f32,
}

impl Handout {
    /// The sheet's size in points, which is the paper turned on its side
    /// for the layout that asks for it.
    pub(crate) fn sheet_pt(self) -> (f32, f32) {
        let (width, height) = self.paper.portrait_pt();
        if self.per_page.landscape() {
            (height, width)
        } else {
            (width, height)
        }
    }
}

impl HandoutSlots {
    /// How many slides one sheet carries.
    pub(crate) fn count(self) -> usize {
        match self {
            Self::Two => 2,
            Self::Three => 3,
            Self::Four => 4,
            Self::Six => 6,
            Self::Nine => 9,
        }
    }

    /// Whether the sheet is turned on its side.
    fn landscape(self) -> bool {
        matches!(self, Self::Four)
    }

    /// The cells the sheet's slides go in, in reading order, and whether
    /// each takes ruled lines beside it.
    fn cells(self, sheet: (f32, f32)) -> Vec<Cell> {
        let content_width = sheet.0 - 2.0 * MARGIN_PT;
        let content_height = sheet.1 - 2.0 * MARGIN_PT;
        let (columns, rows) = match self {
            Self::Two => (1, 2),
            Self::Three => (1, 3),
            Self::Four => (2, 2),
            Self::Six => (2, 3),
            Self::Nine => (3, 3),
        };
        // Three-up keeps its slides in a column of their own so the rest
        // of the width is free for the lines.
        let band_width = if self == Self::Three {
            content_width * THREE_UP_SLIDE_SHARE
        } else {
            content_width
        };
        let cell_width = (band_width - GUTTER_PT * (columns as f32 - 1.0)) / columns as f32;
        let cell_height = (content_height - GUTTER_PT * (rows as f32 - 1.0)) / rows as f32;

        let mut cells = Vec::with_capacity(self.count());
        for row in 0..rows {
            for column in 0..columns {
                cells.push(Cell {
                    left: MARGIN_PT + column as f32 * (cell_width + GUTTER_PT),
                    // Rows run down the sheet, and the page's origin is
                    // at its foot.
                    bottom: sheet.1
                        - MARGIN_PT
                        - (row + 1) as f32 * cell_height
                        - row as f32 * GUTTER_PT,
                    width: cell_width,
                    height: cell_height,
                });
            }
        }
        cells
    }
}

/// Where one slide lands inside its cell: the largest rectangle of the
/// slide's own shape that the cell holds, centred in it.
fn fit(cell: Cell, slide: (f32, f32)) -> (f32, f32, f32) {
    if slide.0 <= 0.0 || slide.1 <= 0.0 {
        return (cell.left, cell.bottom, 0.0);
    }
    let scale = (cell.width / slide.0).min(cell.height / slide.1);
    let width = slide.0 * scale;
    let height = slide.1 * scale;
    (
        cell.left + (cell.width - width) / 2.0,
        cell.bottom + (cell.height - height) / 2.0,
        scale,
    )
}

/// Draw the frame round a placed slide.
fn frame(content: &mut Content, left: f32, bottom: f32, width: f32, height: f32) {
    content.save_state();
    content.set_stroke_gray(RULE_GRAY);
    content.set_line_width(HAIRLINE_PT);
    content.rect(left, bottom, width, height);
    content.stroke();
    content.restore_state();
}

/// Draw the ruled lines beside a three-up slide: the width the slide
/// column leaves, at the slide's own vertical extent.
fn rules(content: &mut Content, cell: Cell, sheet_width: f32, bottom: f32, height: f32) {
    let left = cell.left + cell.width + GUTTER_PT;
    let right = sheet_width - MARGIN_PT;
    if right <= left || height <= RULE_STEP_PT {
        return;
    }
    content.save_state();
    content.set_stroke_gray(RULE_GRAY);
    content.set_line_width(HAIRLINE_PT);
    // From the slide's top down, so the ruling starts level with it and
    // a short slide simply takes fewer lines.
    let mut y = bottom + height - RULE_STEP_PT;
    while y >= bottom {
        content.move_to(left, y);
        content.line_to(right, y);
        y -= RULE_STEP_PT;
    }
    content.stroke();
    content.restore_state();
}

/// Write one sheet: the slides it carries, each named once as a form.
///
/// `slides` holds a form and the slide's size in points, in the order the
/// sheet places them, and is never longer than the layout's slot count.
pub(crate) fn write_sheet(
    writer: &mut Writer,
    handout: Handout,
    slides: &[(Ref, (f32, f32))],
    parent: Ref,
) -> Ref {
    let sheet = handout.sheet_pt();
    let cells = handout.per_page.cells(sheet);
    // A sheet's own space is the page's points, so a slide's form is
    // placed by its own `cm` and nothing else.
    let mut canvas = Canvas::new(Affine::IDENTITY);

    for (slide, cell) in slides.iter().zip(&cells) {
        let (form, size) = *slide;
        let (left, bottom, scale) = fit(*cell, size);
        if scale <= 0.0 {
            continue;
        }
        let width = size.0 * scale;
        let height = size.1 * scale;
        let name = canvas.x_object(form);
        canvas.content.save_state();
        canvas
            .content
            .transform([scale, 0.0, 0.0, scale, left, bottom]);
        canvas.content.x_object(Name(name.as_bytes()));
        canvas.content.restore_state();
        frame(&mut canvas.content, left, bottom, width, height);
        if handout.per_page == HandoutSlots::Three {
            rules(&mut canvas.content, *cell, sheet.0, bottom, height);
        }
    }

    let content_id = writer.flate_stream(&canvas.take_content());
    let page_id = writer.alloc();
    let mut page = writer.pdf.page(page_id);
    page.parent(parent)
        .media_box(Rect::new(0.0, 0.0, sheet.0, sheet.1))
        .contents(content_id);
    canvas.write_resources(page.resources());
    page.finish();
    page_id
}

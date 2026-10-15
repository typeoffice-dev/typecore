//! Two exports of one deck are byte-identical, and nothing in the file
//! comes from the clock or from chance.

mod common;

use slideglance_draw::{
    Affine, Fill, FillRule, Filter, GradientStop, Group, Input, Item, LinearGradient, Mask,
    MaskKind, Opacity, Paint, PathItem, Pattern, Point, Primitive, Rect, Spread, Stops, Stroke,
};
use slideglance_pdf::{PdfDate, PdfError, PdfOptions, PdfPage, export};
use slideglance_pdf_inspect::contains;

use common::{color, filled, rect, slide, solid};

/// A slide holding a translucent gradient, a faded group, a pattern, a
/// masked group and a filtered group.
fn busy() -> slideglance_draw::DisplayList {
    let gradient = LinearGradient {
        start: Point::new(0.0, 0.0),
        end: Point::new(960.0, 0.0),
        stops: Stops::new(vec![
            GradientStop {
                offset: 0.0,
                color: color("FFFFFF", 1.0),
            },
            GradientStop {
                offset: 1.0,
                color: color("336699", 0.4),
            },
        ])
        .expect("stops"),
        spread: Spread::Pad,
        transform: Affine::IDENTITY,
    };
    let background = Item::Path(PathItem::filled(
        rect(0.0, 0.0, 960.0, 540.0),
        Fill {
            paint: Paint::Linear(Box::new(gradient)),
            rule: FillRule::NonZero,
        },
    ));
    let mut faded = Group::new(vec![Item::Path(PathItem {
        stroke: Some(Stroke::new(Paint::Solid(color("000000", 1.0)), 3.0).expect("a stroke")),
        ..PathItem::filled(rect(100.0, 100.0, 300.0, 200.0), solid("336699"))
    })]);
    faded.opacity = Opacity::new(0.6).expect("an opacity");
    let pattern = Pattern::new(
        Rect::new(0.0, 0.0, 8.0, 8.0),
        Affine::IDENTITY,
        vec![filled(rect(2.0, 2.0, 4.0, 4.0), "000000")],
    )
    .expect("a pattern");
    let patterned = Item::Path(PathItem::filled(
        rect(610.0, 210.0, 180.0, 180.0),
        Fill {
            paint: Paint::Pattern(Box::new(pattern)),
            rule: FillRule::NonZero,
        },
    ));
    let mut masked = Group::new(vec![filled(rect(50.0, 400.0, 800.0, 100.0), "CC3300")]);
    masked.mask = Some(Box::new(Mask {
        kind: MaskKind::Luminance,
        items: vec![filled(rect(0.0, 0.0, 480.0, 540.0), "FFFFFF")],
    }));
    let mut blurred = Group::new(vec![filled(rect(500.0, 50.0, 200.0, 100.0), "009900")]);
    blurred.filter = Some(Box::new(
        Filter::new(
            Rect::new(480.0, 40.0, 240.0, 120.0),
            vec![Primitive::GaussianBlur {
                input: Input::SourceGraphic,
                std_dev_x: 3.0,
                std_dev_y: 3.0,
            }],
        )
        .expect("a filter"),
    ));
    slide(vec![
        background,
        Item::Group(faded),
        patterned,
        Item::Group(masked),
        Item::Group(blurred),
    ])
}

#[test]
fn the_same_pages_export_to_the_same_bytes() {
    let list = busy();
    let pages = [PdfPage::new(&list, &[]), PdfPage::new(&list, &[])];
    let options = PdfOptions::default();
    let first = export(&pages, &options).expect("first export");
    let second = export(&pages, &options).expect("second export");
    assert_eq!(first.pdf, second.pdf);
    assert!(first.undrawn.is_empty(), "{:?}", first.undrawn);
}

#[test]
fn the_date_is_the_callers_and_the_trailer_has_no_id() {
    let list = busy();
    let pages = [PdfPage::new(&list, &[])];
    let fixed = export(&pages, &PdfOptions::default()).expect("export");
    assert!(
        contains(&fixed.pdf, b"/CreationDate (D:20000101000000"),
        "the default date is PdfDate::FIXED"
    );
    assert!(contains(&fixed.pdf, b"/ModDate (D:20000101000000"));
    assert!(!contains(&fixed.pdf, b"/ID"), "no file identifier");
    assert!(contains(&fixed.pdf, b"/Producer (slideglance-pdf "));

    let dated = export(
        &pages,
        &PdfOptions {
            creation_date: PdfDate {
                year: 2026,
                month: 9,
                day: 20,
                hour: 8,
                minute: 30,
                second: 5,
            },
            title: Some("Deck".to_string()),
            ..PdfOptions::default()
        },
    )
    .expect("export");
    assert!(contains(&dated.pdf, b"/CreationDate (D:20260920083005"));
    assert!(contains(&dated.pdf, b"/Title (Deck)"));
    assert_ne!(fixed.pdf, dated.pdf);
}

#[test]
fn an_empty_deck_is_refused() {
    assert!(matches!(
        export(&[], &PdfOptions::default()),
        Err(PdfError::NoPages)
    ));
}

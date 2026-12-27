//! A warped body painted (SlideGlance 1's `a_warped_gradient_run_is_laid_over_its_glyphs_box`):
//! a gradient run laid over the box of every warped glyph, one gradient for
//! the whole warped text, a solid run in its colour and a run stating no
//! fill not drawn.

use std::cell::Cell;

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{DisplayList, DrawError, Item, Link, Paint, Path, Rect};
use typecore_model::relationship::Relationship;
use typecore_model::resolve::GradientStop;
use typecore_model::schema::a;
use typecore_text::applied::{ParagraphPaint, RunPaint, TextFill};
use typecore_text::drawn::{DrawnWarp, WarpedGlyph};

use super::fill::RunFills;
use super::links::RunLinks;
use super::warp::warp_items;
use crate::error::RenderError;
use crate::fill::Notes;
use crate::resources::LinkTargets;
use crate::test_support::xml;

fn glyph(run: usize, x: f64) -> Result<WarpedGlyph, DrawError> {
    Ok(WarpedGlyph {
        paragraph: 0,
        run,
        text: "x".to_owned(),
        outline: Path::rect(Rect::new(x, 10.0, 10.0, 20.0))?,
    })
}

fn paints(fills: Vec<Option<TextFill<'_>>>) -> Vec<ParagraphPaint<'_>> {
    vec![ParagraphPaint {
        runs: fills
            .into_iter()
            .map(|fill| RunPaint {
                fill,
                ..RunPaint::default()
            })
            .collect(),
        ..ParagraphPaint::default()
    }]
}

fn paint_of(item: &Item) -> Option<&Paint> {
    match item {
        Item::Path(path) => path.fill.as_ref().map(|f| &f.paint),
        _ => None,
    }
}

#[test]
fn a_warped_gradient_run_is_laid_over_its_glyphs_box() -> Result<(), RenderError> {
    let fill: a::GradientFillProperties = xml(r#"<a:gradFill><a:lin ang="0"/></a:gradFill>"#);
    let gradient = TextFill::Gradient {
        stops: vec![
            GradientStop {
                position: 0.0,
                color: ResolvedColor::opaque(Rgb::new(0xFF, 0, 0)),
            },
            GradientStop {
                position: 1.0,
                color: ResolvedColor::opaque(Rgb::new(0, 0, 0xFF)),
            },
        ],
        fill: &fill,
    };
    let warped = DrawnWarp {
        glyphs: vec![glyph(0, 20.0)?, glyph(0, 60.0)?, glyph(0, 100.0)?],
        ink: Some(Rect::new(20.0, 10.0, 90.0, 20.0)),
    };
    let mut notes = Notes::new();
    let mut list = DisplayList::new(200.0, 100.0)?;
    let items = warp_items(
        &warped,
        &paints(vec![Some(gradient)]),
        (&RunFills::NONE, None, &mut list),
        &mut notes,
    )?;
    assert_eq!(items.len(), 3);
    let Some(Paint::Linear(first)) = paint_of(&items[0]) else {
        panic!("a linear gradient");
    };
    assert!(items.iter().all(|i| paint_of(i) == paint_of(&items[0])));
    // Across the glyphs' box, not the shape's and not one glyph's.
    assert!((first.start.x - 20.0).abs() < 1e-9, "{first:?}");
    assert!((first.end.x - 110.0).abs() < 1e-9, "{first:?}");
    Ok(())
}

#[test]
fn a_solid_run_paints_its_colour_and_a_run_with_no_fill_draws_nothing() -> Result<(), RenderError> {
    let red = ResolvedColor::opaque(Rgb::new(0xFF, 0, 0));
    let warped = DrawnWarp {
        glyphs: vec![glyph(0, 0.0)?, glyph(1, 20.0)?, glyph(2, 40.0)?],
        ink: Some(Rect::new(0.0, 10.0, 50.0, 20.0)),
    };
    let mut notes = Notes::new();
    let mut list = DisplayList::new(200.0, 100.0)?;
    let items = warp_items(
        &warped,
        &paints(vec![Some(TextFill::Solid(red)), Some(TextFill::None), None]),
        (&RunFills::NONE, None, &mut list),
        &mut notes,
    )?;
    assert_eq!(items.len(), 2);
    assert_eq!(paint_of(&items[0]), Some(&Paint::Solid(red)));
    // A run stating no fill at all draws opaque black.
    assert_eq!(
        paint_of(&items[1]),
        Some(&Paint::Solid(ResolvedColor::opaque(Rgb::new(0, 0, 0))))
    );
    Ok(())
}

/// Reads the action of a link as its address, one of no action as a link that leads nowhere, and
/// counts the links asked for.
struct Counted(Cell<usize>);

impl LinkTargets for Counted {
    fn link(&self, link: &a::Hyperlink, _: &[Relationship]) -> Option<Link> {
        self.0.set(self.0.get() + 1);
        Some(Link::Url(link.action.as_deref()?.into()))
    }
}

#[test]
fn the_link_of_a_run_is_asked_for_once_wherever_it_leads() -> Result<(), RenderError> {
    let to = |action: Option<&str>| a::Hyperlink {
        action: action.map(Into::into),
        ..a::Hyperlink::default()
    };
    // For each link: the items drawn, three glyphs in one group or each alone.
    for (link, drawn) in [
        (to(Some("https://example.com/")), 1),
        (to(Some("javascript:x")), 3),
        (to(None), 3),
    ] {
        let warped = DrawnWarp {
            glyphs: vec![glyph(0, 0.0)?, glyph(0, 20.0)?, glyph(0, 40.0)?],
            ink: Some(Rect::new(0.0, 10.0, 50.0, 20.0)),
        };
        let paints = [ParagraphPaint {
            runs: vec![RunPaint {
                click: Some(&link),
                ..RunPaint::default()
            }],
            ..ParagraphPaint::default()
        }];
        let targets = Counted(Cell::new(0));
        let links = RunLinks {
            targets: &targets,
            rels: &[],
        };
        let mut list = DisplayList::new(200.0, 100.0)?;
        let items = warp_items(
            &warped,
            &paints,
            (&RunFills::NONE, Some(&links), &mut list),
            &mut Notes::new(),
        )?;
        assert_eq!((items.len(), targets.0.get()), (drawn, 1), "{link:?}");
    }
    Ok(())
}

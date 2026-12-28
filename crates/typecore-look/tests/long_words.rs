//! Words a document holds are laid out up to a number of characters, however many it states:
//! each character laid out takes some hundred bytes, and one name may have millions.

use egui::epaint::ClippedShape;
use egui::{Context, RawInput, Shape, Ui};
use typecore_l10n::{SHOWN_LINE, SHOWN_PASSAGE};
use typecore_look::Look;
use typecore_look::widgets::{Label, ListSection, SectionName, SectionedList};

/// The letters of every text drawn.
fn letters(shapes: &[ClippedShape]) -> usize {
    fn of(shape: &Shape) -> usize {
        match shape {
            Shape::Text(text) => text.galley.rows.iter().map(|r| r.row.glyphs.len()).sum(),
            Shape::Vec(shapes) => shapes.iter().map(of).sum(),
            _ => 0,
        }
    }
    shapes.iter().map(|s| of(&s.shape)).sum()
}

/// The most letters a pass of `show` draws, over the passes egui takes to settle.
fn drawn(mut show: impl FnMut(&mut Ui)) -> usize {
    let ctx = Context::default();
    (0..3)
        .map(|_| {
            let mut output = ctx.run_ui(RawInput::default(), &mut show);
            output.textures_delta.clear();
            letters(&output.shapes)
        })
        .max()
        .unwrap_or(0)
}

#[test]
fn a_label_lays_out_a_bounded_number_of_letters() {
    let label = |letters: usize| {
        let words = "m".repeat(letters);
        drawn(|ui| {
            ui.add(Label::written(words.as_str()));
        })
    };
    assert_eq!(label(1_000), 1_000);
    assert_eq!(label(SHOWN_PASSAGE * 4), SHOWN_PASSAGE);
}

#[test]
fn a_section_name_lays_out_a_bounded_number_of_letters() {
    let look = Look::new();
    let name = "m".repeat(SHOWN_LINE * 4);
    let sections = [ListSection::named(SectionName::Written(name), 0)];
    let most = drawn(|ui| {
        SectionedList::new(&look, "sections", &sections, 40.0).show(ui, |_, _| {});
    });
    assert_eq!(most, SHOWN_LINE);
}

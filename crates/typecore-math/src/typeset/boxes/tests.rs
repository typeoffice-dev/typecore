use super::*;
use crate::typeset::test_sizes::{laid_out_size, level_sizes};
use crate::typeset::{Drawable, Glyph, MathFontSource, Typeset, TypesetOptions, typeset_omml_with};

const SIZE: f64 = 20.0;

fn set(omml: &str) -> Typeset {
    let source = MathFontSource::bundled();
    let face = source.face().expect("the bundled face parses");
    typeset_omml_with(
        omml,
        TypesetOptions {
            font_size_pt: SIZE,
            max_width_pt: None,
        },
        &face,
    )
    .expect("the equation typesets")
}

fn equation(body: &str) -> String {
    format!(
        "<m:oMath xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\">{body}</m:oMath>"
    )
}

fn display(body: &str) -> Typeset {
    set(&equation(body))
}

fn text(body: &str) -> Typeset {
    set(&crate::inline_omml(&equation(body)))
}

fn run(text: &str) -> String {
    format!("<m:r><m:t>{text}</m:t></m:r>")
}

fn nary(chr: char, pr: &str) -> String {
    format!(
        "<m:nary><m:naryPr><m:chr m:val=\"{chr}\"/>{pr}</m:naryPr><m:sub>{}</m:sub><m:sup>{}</m:sup><m:e>{}</m:e></m:nary>",
        run("i"),
        run("n"),
        run("x")
    )
}

fn glyphs(set: &Typeset) -> Vec<&Glyph> {
    set.drawables
        .iter()
        .filter_map(|d| match d {
            Drawable::Glyph(g) => Some(g),
            Drawable::Rule(_) | Drawable::Line(_) => None,
        })
        .collect()
}

/// The operand: the last glyph drawn at the equation's own size.
fn operand(set: &Typeset) -> &Glyph {
    glyphs(set)
        .into_iter()
        .rfind(|g| (g.size - SIZE).abs() < 1e-6)
        .expect("the operand is drawn")
}

/// The scripts: the glyphs drawn smaller than the equation.
fn scripts(set: &Typeset) -> Vec<&Glyph> {
    glyphs(set)
        .into_iter()
        .filter(|g| g.size < SIZE - 1e-6)
        .collect()
}

/// Where the limits end.
fn limits_end(set: &Typeset) -> f64 {
    scripts(set)
        .iter()
        .map(|g| g.x + g.advance)
        .fold(f64::MIN, f64::max)
}

/// The baseline of the lower script.
fn lower_script(set: &Typeset) -> f64 {
    scripts(set).iter().map(|g| g.y).fold(f64::MIN, f64::max)
}

#[test]
fn a_display_operator_with_hidden_limits_keeps_room_above_it() {
    let hidden = display(&nary(
        '\u{2211}',
        "<m:limLoc m:val=\"undOvr\"/><m:subHide m:val=\"1\"/><m:supHide m:val=\"1\"/>",
    ));
    // With only the upper limit hidden nothing stands above the sign.
    let open = display(&nary(
        '\u{2211}',
        "<m:limLoc m:val=\"undOvr\"/><m:supHide m:val=\"1\"/>",
    ));
    let room = hidden.ascent - open.ascent;
    assert!((room - 5.0).abs() < 0.05, "{room} pt above the sign");
}

#[test]
fn a_display_operand_starts_where_limits_beside_the_operator_end() {
    let set = display(&nary('\u{2211}', "<m:limLoc m:val=\"subSup\"/>"));
    let gap = operand(&set).x - limits_end(&set);
    assert!(gap.abs() < 0.05, "the operand stands {gap} pt off");
}

#[test]
fn a_text_operand_stands_off_the_limits() {
    for chr in ['\u{2211}', '\u{222B}'] {
        let set = text(&nary(chr, "<m:limLoc m:val=\"undOvr\"/>"));
        let gap = operand(&set).x - limits_end(&set);
        assert!(
            (gap - 3.0).abs() < 0.05,
            "{chr}: the operand stands {gap} pt off"
        );
    }
}

/// The face's script constants, in em.
fn script_constants() -> (f64, f64) {
    let source = MathFontSource::bundled();
    let face = source.face().expect("the bundled face parses");
    let c = face
        .nary_constants()
        .expect("the bundled face has a MATH table");
    (c.superscript_shift_up, c.subscript_shift_down)
}

#[test]
fn a_superscript_rises_by_the_shift_up_alone_whatever_its_base() {
    let (up, _) = script_constants();
    // Tall letters reach far above the shift, where a baseline drop
    // below the base's top would lift the script (PowerPoint 16.113:
    // b squared's 2 stands 0.364 em up in Cambria Math at every size).
    for base in [run("b"), run("f")] {
        let set = text(&format!(
            "<m:sSup><m:e>{base}</m:e><m:sup>{}</m:sup></m:sSup>",
            run("2")
        ));
        let rise = -scripts(&set)[0].y;
        assert!(
            (rise - up * SIZE).abs() < 0.05,
            "{base}: the script rises {rise} pt, not {} pt",
            up * SIZE
        );
    }
}

#[test]
fn a_subscript_drops_by_the_shift_down_alone_whatever_its_base() {
    let (_, down) = script_constants();
    // A descender reaches below the baseline, where a baseline drop
    // below the base's bottom would lower the script.
    for base in [run("y"), run("x")] {
        let set = text(&format!(
            "<m:sSub><m:e>{base}</m:e><m:sub>{}</m:sub></m:sSub>",
            run("1")
        ));
        let drop = lower_script(&set);
        assert!(
            (drop - down * SIZE).abs() < 0.05,
            "{base}: the script drops {drop} pt, not {} pt",
            down * SIZE
        );
    }
}

/// A text sum's sign is centred on the axis and its limits stand the
/// script shifts plus `INLINE_LIMIT_SPREAD_EM` off the baseline; a
/// product and a lower limit alone do the same.
#[test]
fn a_text_sum_centres_its_sign_and_spreads_its_limits() {
    use crate::typeset::nary::INLINE_LIMIT_SPREAD_EM;
    let bytes = MathFontSource::bundled();
    let face = bytes.face().expect("the bundled face parses");
    let c = face.nary_constants().expect("the face has MATH constants");
    for chr in ['\u{2211}', '\u{220F}'] {
        let set = text(&nary(chr, ""));
        let Some(Drawable::Glyph(sign)) = set.drawables.first() else {
            panic!("the sign is drawn first: {set:?}");
        };
        let (bottom, top) = face.ink_extent_em(sign.id).expect("the sign inks");
        let centre = -sign.y / SIZE + f64::midpoint(bottom, top);
        assert!(
            (centre - c.axis).abs() < 1e-3,
            "{chr}: the sign's ink is centred at {centre} em, the axis at {}",
            c.axis
        );
        let upper = scripts(&set).iter().map(|g| g.y).fold(f64::MAX, f64::min);
        let lower = lower_script(&set);
        assert!(
            (-upper - (c.superscript_shift_up + INLINE_LIMIT_SPREAD_EM) * SIZE).abs() < 0.05,
            "{chr}: the upper limit at {} pt",
            -upper
        );
        // With both limits the gap between them may lower this one.
        assert!(
            lower > (c.subscript_shift_down + INLINE_LIMIT_SPREAD_EM) * SIZE - 0.05,
            "{chr}: the lower limit at {lower} pt"
        );
    }
    let alone = text(&format!(
        "<m:nary><m:naryPr><m:chr m:val=\"\u{2211}\"/><m:supHide m:val=\"1\"/></m:naryPr><m:sub>{}</m:sub><m:sup/><m:e>{}</m:e></m:nary>",
        run("i"),
        run("x")
    ));
    let lower = lower_script(&alone);
    assert!(
        (lower - (c.subscript_shift_down + INLINE_LIMIT_SPREAD_EM) * SIZE).abs() < 0.05,
        "a lower limit alone at {lower} pt"
    );
}

/// How far the ink of `set` reaches above its baseline, each glyph at
/// the exact size it was laid out at (its advance over the face's).
fn laid_out_ink_top(set: &Typeset) -> f64 {
    let source = MathFontSource::bundled();
    let face = source.face().expect("the bundled face parses");
    glyphs(set)
        .into_iter()
        .filter_map(|g| {
            let exact = laid_out_size(&face, &level_sizes(&face, SIZE), g);
            face.ink_extent_em(g.id).map(|(_, top)| top * exact - g.y)
        })
        .fold(f64::MIN, f64::max)
}

/// A text-style sum or product reports its box
/// `INLINE_UPPER_LIMIT_REACH_EM` above its upper limit's ink, where
/// that is its top; in display style the box does not reach it.
#[test]
fn a_text_nary_box_reaches_above_its_upper_limit() {
    use crate::typeset::nary::INLINE_UPPER_LIMIT_REACH_EM;
    let source = MathFontSource::bundled();
    let face = source.face().expect("the bundled face parses");
    // The ink top of the script standing highest: the upper limit.
    let upper_top = |set: &Typeset| {
        let limit = scripts(set)
            .into_iter()
            .min_by(|a, b| a.y.total_cmp(&b.y))
            .expect("the limits are drawn");
        let exact = laid_out_size(&face, &level_sizes(&face, SIZE), limit);
        face.ink_extent_em(limit.id)
            .map_or(0.0, |(_, top)| top * exact)
            - limit.y
    };
    for chr in ['\u{2211}', '\u{220F}'] {
        let set = text(&nary(chr, ""));
        let reach = INLINE_UPPER_LIMIT_REACH_EM * SIZE;
        let above = set.ascent - upper_top(&set);
        assert!(
            above >= reach - 1e-6,
            "{chr}: the box reaches {above} pt above its upper limit"
        );
        let shown = display(&nary(chr, ""));
        assert!(
            shown.ascent < upper_top(&shown) + reach - 1e-6,
            "{chr} in display style reaches {} pt above its upper limit",
            shown.ascent - upper_top(&shown)
        );
    }
}

/// An outermost superscript that sets the equation's top reports its
/// box `SUPERSCRIPT_BOX_BELOW_INK_EM` below its ink; one below its
/// base's top, and one inside a fraction, report their ink.
#[test]
fn a_script_setting_the_top_reports_its_box_below_its_ink() {
    let squared = text(&format!(
        "<m:sSup><m:e>{}</m:e><m:sup>{}</m:sup></m:sSup>",
        run("b"),
        run("2")
    ));
    let below = laid_out_ink_top(&squared) - squared.ascent;
    assert!(
        (below - SUPERSCRIPT_BOX_BELOW_INK_EM * SIZE).abs() < 0.02,
        "b squared's box stops {below} pt below its ink"
    );
    let low = text(&format!(
        "<m:sSup><m:e>{}</m:e><m:sup>{}</m:sup></m:sSup>",
        run("f"),
        run(".")
    ));
    let below = laid_out_ink_top(&low) - low.ascent;
    assert!(
        below.abs() < 1e-3,
        "f to the dot's box stops {below} pt below its ink"
    );
    let inside = text(&format!(
        "<m:f><m:num><m:sSup><m:e>{}</m:e><m:sup>{}</m:sup></m:sSup></m:num><m:den>{}</m:den></m:f>",
        run("b"),
        run("2"),
        run("c")
    ));
    let below = laid_out_ink_top(&inside) - inside.ascent;
    assert!(
        below < 0.02,
        "a numerator's script is its ink: the box stops {below} pt below it"
    );
}

/// The box reaches `RADICAL_REACH_ABOVE_RULE_EM` above the rule, not
/// `RadicalExtraAscender`.
#[test]
fn a_text_radical_reaches_its_measured_reach_above_its_rule() {
    let set = text(
        "<m:rad><m:radPr><m:degHide m:val=\"1\"/></m:radPr><m:deg/><m:e><m:r><m:t>x</m:t></m:r></m:e></m:rad>",
    );
    let rule = set
        .drawables
        .iter()
        .find_map(|d| match d {
            Drawable::Rule(r) => Some(r.y),
            Drawable::Glyph(_) | Drawable::Line(_) => None,
        })
        .expect("the radical draws its rule");
    let reach = RADICAL_REACH_ABOVE_RULE_EM * SIZE;
    assert!(
        (set.ascent + rule - reach).abs() < 0.05,
        "ascent {} against the rule's top {} and the reach {reach}",
        set.ascent,
        -rule
    );
}

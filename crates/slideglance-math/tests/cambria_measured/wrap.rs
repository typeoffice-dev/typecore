//! The long equation of `testing/powerpoint-probes/math-wrap` set in boxes of
//! many widths at 14, 18, 24 and 32 pt, against where PowerPoint broke it and
//! where it put each glyph (`readings.json`).

use std::path::PathBuf;

use serde_json::Value;

use super::*;

fn readings() -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/powerpoint-probes/math-wrap/readings.json");
    let text = std::fs::read_to_string(&path).expect("the probe's readings");
    serde_json::from_str(&text).expect("JSON")
}

/// Each line of an equation set `size` pt in a column `column` px wide: the
/// origins of its glyphs, in pt.
fn lines(bytes: &[u8], members: &[String], size: f64, column: f64) -> Vec<Vec<f64>> {
    let body: String = members.iter().map(|m| r(m)).collect();
    let index = math_index(bytes);
    let face = MathFace::new(bytes, index).expect("the face parses");
    let typeset = typeset_omml_with(
        &o_math(&body),
        TypesetOptions {
            font_size_pt: size,
            max_width_pt: Some(column * 0.75),
        },
        &face,
    )
    .expect("the equation typesets");
    let mut rows: Vec<(f64, Vec<f64>)> = Vec::new();
    for d in typeset.drawables {
        let Drawable::Glyph(g) = d else { continue };
        match rows.iter_mut().find(|(y, _)| (y - g.y).abs() < 0.5) {
            Some((_, xs)) => xs.push(g.x),
            None => rows.push((g.y, vec![g.x])),
        }
    }
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    rows.into_iter()
        .map(|(_, mut xs)| {
            xs.sort_by(f64::total_cmp);
            xs
        })
        .collect()
}

/// PowerPoint 16.113 for Mac breaks a displayed equation wider than its
/// column before its operators, at the column's own width whatever the
/// box's insets and the paragraph's alignment, and steps each glyph by its
/// advance rounded to 1/8 pt plus its italic correction and the space
/// after it. Every box of the probe whose glyphs all reached the page is
/// set here: its lines hold the members PowerPoint's held, and each glyph
/// stands as far after the one before it as PowerPoint put it, to 0.005 pt.
pub(super) fn a_long_equation_breaks_and_steps_where_powerpoint_set_it(
    bytes: &[u8],
) -> Result<(), Failed> {
    let readings = readings();
    let mut boxes = 0;
    for (deck, entry) in readings.as_object().expect("decks") {
        let size = entry["size"].as_f64().unwrap_or(18.0);
        for slide in entry["slides"].as_array().expect("slides") {
            let members: Vec<String> = entry["members"]
                .as_array()
                .expect("members")
                .iter()
                .map(|v| v.as_str().expect("a member").to_owned())
                .collect();
            let theirs = slide["lines"].as_array().expect("lines");
            let held: Vec<u64> = theirs
                .iter()
                .map(|l| l["members"].as_u64().expect("a count"))
                .collect();
            if held.iter().sum::<u64>() != members.len() as u64 {
                // Part of the equation ran off the slide.
                continue;
            }
            let column = slide["column_px"].as_f64().expect("a column");
            let ours = lines(bytes, &members, size, column);
            let our_held: Vec<u64> = ours.iter().map(|l| l.len() as u64).collect();
            if our_held != held {
                return Err(format!(
                    "{deck} column {column}: lines of {our_held:?} where PowerPoint set {held:?}"
                )
                .into());
            }
            for (k, (line, their)) in ours.iter().zip(theirs).enumerate() {
                let origins: Vec<f64> = their["origins_pt"]
                    .as_array()
                    .expect("origins")
                    .iter()
                    .map(|v| v.as_f64().expect("a number"))
                    .collect();
                // PowerPoint writes each origin to 0.005 pt, so the steps
                // between neighbours are compared, not the sums of them.
                let steps =
                    |xs: &[f64]| -> Vec<f64> { xs.windows(2).map(|w| w[1] - w[0]).collect() };
                for (i, (ours, theirs)) in steps(line).iter().zip(steps(&origins)).enumerate() {
                    if (ours - theirs).abs() > 0.005 {
                        return Err(format!(
                            "{deck} column {column} line {k}: glyph {} stands {ours:.4} pt after glyph {i} where PowerPoint put it {theirs:.4}",
                            i + 1
                        )
                        .into());
                    }
                }
            }
            boxes += 1;
        }
    }
    if boxes < 250 {
        return Err(format!("only {boxes} boxes compared").into());
    }
    Ok(())
}

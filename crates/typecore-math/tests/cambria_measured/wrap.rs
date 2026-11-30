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
    rows(bytes, members, size, column)
        .into_iter()
        .map(|(_, xs)| xs)
        .collect()
}

/// Each line of an equation set `size` pt in a column `column` px wide: its
/// baseline and the origins of its glyphs, in pt, top line first.
fn rows(bytes: &[u8], members: &[String], size: f64, column: f64) -> Vec<(f64, Vec<f64>)> {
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
        .map(|(y, mut xs)| {
            xs.sort_by(f64::total_cmp);
            (y, xs)
        })
        .collect()
}

/// The boxes of the probe whose glyphs all reached the page: the deck, the
/// size, the members, and the slide's reading.
fn whole_boxes(readings: &Value) -> Vec<(String, f64, Vec<String>, Value)> {
    let mut out = Vec::new();
    for (deck, entry) in readings.as_object().expect("decks") {
        let size = entry["size"].as_f64().unwrap_or(18.0);
        let members: Vec<String> = entry["members"]
            .as_array()
            .expect("members")
            .iter()
            .map(|v| v.as_str().expect("a member").to_owned())
            .collect();
        for slide in entry["slides"].as_array().expect("slides") {
            let held: u64 = slide["lines"]
                .as_array()
                .expect("lines")
                .iter()
                .map(|l| l["members"].as_u64().expect("a count"))
                .sum();
            if held == members.len() as u64 {
                out.push((deck.clone(), size, members.clone(), slide.clone()));
            }
        }
    }
    out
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

/// PowerPoint 16.113 for Mac sets the lines of a broken Cambria Math
/// equation a line height of the face apart, by its `hhea` ascender and
/// descender (1946 and 455 of 2048 units): the face sets `USE_TYPO_METRICS`
/// in a version 3 `OS/2` table, which defines no such bit, and the typo
/// values (1593, 455 and a 353 line gap) would stand the lines 1.45 pt
/// further apart at 24 pt. PowerPoint's baselines are read from the page at
/// 96 dpi and each sits up to a pixel off its line, so the steps are
/// compared as the mean over every box of a size: ours stand within a
/// quarter pixel of PowerPoint's.
pub(super) fn a_broken_equation_s_lines_stand_as_far_apart_as_powerpoint_set_them(
    bytes: &[u8],
) -> Result<(), Failed> {
    let readings = readings();
    let boxes = whole_boxes(&readings);
    // Per size: the summed spans of our lines and PowerPoint's, in px, and the steps in them.
    let mut spans: Vec<(f64, f64, f64, usize)> = Vec::new();
    for (_, size, members, slide) in &boxes {
        let column = slide["column_px"].as_f64().expect("a column");
        let theirs: Vec<f64> = slide["lines"]
            .as_array()
            .expect("lines")
            .iter()
            .map(|l| l["baseline_px"].as_f64().expect("a baseline"))
            .collect();
        let ours: Vec<f64> = rows(bytes, members, *size, column)
            .iter()
            .map(|(y, _)| y / 0.75)
            .collect();
        if theirs.len() < 2 || ours.len() != theirs.len() {
            continue;
        }
        let at = match spans.iter().position(|s| s.0 == *size) {
            Some(i) => i,
            None => {
                spans.push((*size, 0.0, 0.0, 0));
                spans.len() - 1
            }
        };
        spans[at].1 += ours[ours.len() - 1] - ours[0];
        spans[at].2 += theirs[theirs.len() - 1] - theirs[0];
        spans[at].3 += theirs.len() - 1;
    }
    for (size, ours, theirs, steps) in &spans {
        let (ours, theirs) = (ours / *steps as f64, theirs / *steps as f64);
        if (ours - theirs).abs() > 0.25 {
            return Err(format!(
                "at {size} pt the lines stand {ours:.2} px apart where PowerPoint set them {theirs:.2} px apart ({steps} steps)"
            )
            .into());
        }
    }
    if boxes.len() < 250 || spans.len() < 4 {
        return Err(format!(
            "only {} boxes at {} sizes compared",
            boxes.len(),
            spans.len()
        )
        .into());
    }
    Ok(())
}

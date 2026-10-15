use super::*;

/// Every catalogue row whose face was read into
/// `data/catalogue-ratios.tsv` states the ratios
/// [`FontMetricVector::from_face`] reads from that face's file: ascender
/// and descender as `ttf-parser` reports them, heights from the
/// outlines, and the mean advance of the same sample.
#[test]
fn catalogue_agrees_with_the_font_files() {
    const RATIOS: &str = include_str!("../../data/catalogue-ratios.tsv");
    const TOLERANCE: f32 = 0.006;
    struct Row<'a> {
        family: &'a str,
        aliases: Vec<&'a str>,
        weight: u16,
        values: [f32; 5],
    }
    let rows: Vec<Row<'_>> = RATIOS
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
        .map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            let n = |i: usize| f[i].parse::<f32>().expect("a ratio");
            Row {
                family: f[0],
                aliases: f[1].split('|').filter(|a| !a.is_empty()).collect(),
                weight: f[2].parse().expect("a weight"),
                values: [n(3), n(4), n(5), n(6), n(7)],
            }
        })
        .collect();
    let mut wrong = Vec::new();
    let mut checked = 0;
    for row in known_rows() {
        let v = row.vector;
        let by_alias: Vec<&Row<'_>> = rows
            .iter()
            .filter(|r| r.aliases.iter().any(|a| a.eq_ignore_ascii_case(row.family)))
            .collect();
        let candidates: Vec<&Row<'_>> = if by_alias.is_empty() {
            rows.iter()
                .filter(|r| r.family.eq_ignore_ascii_case(row.family))
                .collect()
        } else {
            by_alias
        };
        let Some(file) = candidates
            .into_iter()
            .min_by_key(|r| r.weight.abs_diff(v.weight))
        else {
            continue;
        };
        checked += 1;
        let catalogue = [
            v.effective_ascender_ratio,
            v.effective_descender_ratio,
            v.x_height_ratio,
            v.cap_height_ratio,
            v.avg_advance_ratio,
        ];
        let fields = ["ascender", "descender", "x height", "cap height", "advance"];
        for ((field, file), catalogue) in fields.iter().zip(file.values).zip(catalogue) {
            if (file - catalogue).abs() > TOLERANCE {
                wrong.push(format!(
                    "{} {field}: catalogue {catalogue:.3}, file {file:.3}",
                    row.family
                ));
            }
        }
    }
    assert!(
        checked >= 100,
        "only {checked} catalogue rows have a file to check against"
    );
    assert!(
        wrong.is_empty(),
        "{} values differ:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

fn vec_with(panose: Option<Panose>, asc: f32, x: f32, cap: f32, adv: f32) -> FontMetricVector {
    FontMetricVector {
        panose,
        weight: 400,
        italic_angle: 0.0,
        effective_ascender_ratio: asc,
        effective_descender_ratio: 0.25,
        x_height_ratio: x,
        cap_height_ratio: cap,
        avg_advance_ratio: adv,
    }
}

#[test]
fn metric_for_family_known_yu_gothic() {
    let m = metric_for_family("Yu Gothic").expect("Yu Gothic in catalogue");
    assert_eq!(m.weight, 400);
    assert!(m.x_height_ratio > 0.0);
}

#[test]
fn metric_for_family_case_insensitive() {
    let a = metric_for_family("calibri").expect("lowercase");
    let b = metric_for_family("Calibri").expect("titlecase");
    assert_eq!(a.weight, b.weight);
    assert_eq!(a.x_height_ratio, b.x_height_ratio);
}

#[test]
fn metric_for_family_unknown_returns_none() {
    assert!(metric_for_family("DefinitelyNotAFont").is_none());
}

#[test]
fn metric_distance_zero_for_identical_vectors() {
    let v = vec_with(Some([2, 11, 5, 0, 0, 0, 0, 0, 0, 0]), 0.9, 0.5, 0.7, 0.5);
    assert!(metric_distance(&v, &v).abs() < 1e-6);
}

#[test]
fn metric_distance_penalises_panose_family_mismatch() {
    let serif = vec_with(Some([2, 2, 5, 0, 0, 0, 0, 0, 0, 0]), 0.9, 0.5, 0.7, 0.5);
    let symbol = vec_with(Some([5, 0, 0, 0, 0, 0, 0, 0, 0, 0]), 0.9, 0.5, 0.7, 0.5);
    assert!(metric_distance(&serif, &symbol) >= 4.0);
}

#[test]
fn metric_distance_smaller_for_metric_clone() {
    // Calibri vs Carlito are metric clones - they should be much
    // closer than Calibri vs Times New Roman.
    let calibri = metric_for_family("Calibri").unwrap();
    let carlito = metric_for_family("Carlito").unwrap();
    let times = metric_for_family("Times New Roman").unwrap();
    let close = metric_distance(&calibri, &carlito);
    let far = metric_distance(&calibri, &times);
    assert!(close < far, "close={close}, far={far}");
    assert!(close < 0.1, "close={close} should be near-zero");
}

#[test]
fn yu_gothic_closest_substitute_is_a_japanese_face() {
    let resolver = MetricResolver::new();
    let pick = resolver
        .best_substitute_for("Yu Gothic")
        .expect("substitute exists");
    let candidates = [
        "Yu Gothic",
        "Yu Gothic UI",
        "Yu Gothic Medium",
        "Hiragino Sans",
        "Hiragino Kaku Gothic ProN",
        "Hiragino Kaku Gothic Pro",
        "Meiryo",
        "Meiryo UI",
        "MS Gothic",
        "MS PGothic",
        "MS UI Gothic",
        "Source Han Sans JP",
        "Noto Sans JP",
        "Apple SD Gothic Neo",
        "Malgun Gothic",
        "PingFang SC",
        "PingFang TC",
        "Microsoft YaHei",
        "Microsoft YaHei UI",
        "Microsoft JhengHei",
        "Microsoft JhengHei UI",
        "IPAGothic",
    ];
    assert!(
        candidates.contains(&pick),
        "Yu Gothic substitute resolved to {pick}, expected a CJK gothic face"
    );
}

#[test]
fn calibri_closest_substitute_is_carlito_or_corbel() {
    let resolver = MetricResolver::new();
    let pick = resolver
        .best_substitute_for("Calibri")
        .expect("substitute exists");
    // Carlito is the dedicated metric clone; Corbel is the next-
    // closest Microsoft humanist sans. Either is a great pick.
    assert!(
        ["Calibri", "Calibri Light", "Carlito", "Corbel"].contains(&pick),
        "Calibri substitute resolved to {pick}"
    );
}

#[test]
fn times_new_roman_substitute_is_a_serif() {
    let resolver = MetricResolver::new();
    let pick = resolver
        .best_substitute_for("Times New Roman")
        .expect("substitute exists");
    assert!(
        [
            "Times New Roman",
            "Times",
            "Tinos",
            "Liberation Serif",
            "Source Serif Pro"
        ]
        .contains(&pick),
        "Times substitute resolved to {pick}"
    );
}

/// The face `family` is nearest to among the ones it could stand in
/// for.
/// Faces drawn alike stand in for each other though their lines are
/// spaced apart: the ascender and descender weigh less than the
/// letters, so Arial's nearest is Helvetica, the face a Mac sets in
/// its place, and Times New Roman's is its metric clone.
#[test]
fn a_face_drawn_alike_is_nearer_than_one_spaced_alike() {
    assert_eq!(nearest_sibling("Arial").as_deref(), Some("Helvetica"));
    assert_eq!(
        nearest_sibling("Times New Roman").as_deref(),
        Some("Liberation Serif")
    );
}

fn nearest_sibling(family: &str) -> Option<String> {
    let target = metric_for_family(family)?;
    let mut scored: Vec<(&'static str, f32)> = metric_siblings_of(family)
        .map(|(name, vector)| (name, metric_distance(&target, vector)))
        .collect();
    scored.sort_by(|a, b| {
        a.1.partial_cmp(&b.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.0.cmp(b.0))
    });
    scored.first().map(|(name, _)| (*name).to_owned())
}

/// A Latin sans stands in for a Latin sans.
///
/// Ten faces rather than one, because a single one can be satisfied
/// by moving a weight until it comes out right while the others stay
/// wrong. Each of these measures nearest to something a deck asking
/// for a Latin sans cannot be given: `Inter Display` to
/// `Apple SD Gothic Neo`, `DejaVu Sans` and `Verdana` to
/// `Roboto Mono`, `Corbel` and `Candara` to `EB Garamond`,
/// `PT Sans Narrow` to a handwriting face.
#[test]
fn a_latin_sans_stands_in_for_a_latin_sans() {
    for family in [
        "Inter",
        "Inter Display",
        "DejaVu Sans",
        "Corbel",
        "Candara",
        "Verdana",
        "Montserrat",
        "Alata",
        "Source Sans Pro",
        "PT Sans Narrow",
    ] {
        let near = nearest_sibling(family).expect("a catalogued Latin sans has siblings");
        assert_eq!(
            script_of_family(&near),
            Some(FaceScript::Latin),
            "{family} would be set in {near}, which is cut for another script"
        );
        assert_eq!(
            letterform_of_family(&near),
            Some(Letterform::Sans),
            "{family} would be set in {near}"
        );
    }
}

/// The pool a substitute is chosen from holds one script and one
/// letterform, so no weight can put a wrong answer into it.
///
/// This looks at no distance at all, which is why nothing in
/// [`metric_distance`] can be moved to make it pass.
#[test]
fn a_sibling_pool_holds_one_script_and_one_letterform() {
    for (family, script, form) in [
        ("Inter Display", FaceScript::Latin, Letterform::Sans),
        ("EB Garamond", FaceScript::Latin, Letterform::Serif),
        ("JetBrains Mono", FaceScript::Latin, Letterform::Mono),
        ("Caveat", FaceScript::Latin, Letterform::Script),
        ("Yu Gothic", FaceScript::Jpan, Letterform::Sans),
        ("Yu Mincho", FaceScript::Jpan, Letterform::Serif),
        ("Malgun Gothic", FaceScript::Hang, Letterform::Sans),
        ("Batang", FaceScript::Hang, Letterform::Serif),
        ("SimSun", FaceScript::Hans, Letterform::Serif),
        ("MingLiU", FaceScript::Hant, Letterform::Serif),
    ] {
        let pool: Vec<&str> = metric_siblings_of(family).map(|(name, _)| name).collect();
        assert!(!pool.is_empty(), "{family} has no siblings at all");
        assert!(
            !pool.iter().any(|name| name.eq_ignore_ascii_case(family)),
            "{family} is its own sibling"
        );
        for name in pool {
            assert_eq!(
                script_of_family(name),
                Some(script),
                "{name} is in {family}'s pool"
            );
            assert_eq!(
                letterform_of_family(name),
                Some(form),
                "{name} is in {family}'s pool"
            );
        }
    }
}

/// Every row's PANOSE agrees with the script and the letterform
/// beside it.
///
/// The three columns are filled from different evidence, so a row
/// where they disagree convicts one of them. This is the only check
/// on PANOSE that needs no font file, and it is worth having for a
/// reason the `Consolas` row shows: **a row can be wrong in a way no
/// request ever reaches.** Its family kind said Latin Hand-written
/// for a monospace face, and no fallback answer changed, because the
/// letterform column was already keeping it among the monospaces.
/// A wrong number in a column [`metric_distance`] reads is a defect
/// with a trigger rather than a harmless one: the axis masking it
/// stops masking it the day a row is added.
///
/// **Byte 3 means something different for a CJK face.** Han, kana
/// and Hangul sit on a fixed grid, so every Gothic and every Mincho
/// states 9 there and none of them is a monospace in the sense this
/// catalogue's `Mono` means. The proportion check is therefore Latin
/// only.
///
/// Six of the ten bytes - weight, contrast, stroke variation, arm
/// style, letterform, midline and x-height - say nothing the other
/// two columns can contradict, and checking those needs the faces.
#[test]
fn every_panose_agrees_with_its_row() {
    let mut wrong = Vec::new();
    for (family, vector) in known_metric_fonts() {
        let Some(panose) = vector.panose else {
            continue;
        };
        let form = letterform_of_family(family);
        let latin = script_of_family(family) == Some(FaceScript::Latin);
        // Family kind: 2 Latin Text, 3 Latin Hand-written,
        // 4 Latin Decorative.
        match (panose[0], form) {
            (2, Some(Letterform::Script)) => {
                wrong.push(format!(
                    "{family}: byte 0 is 2, a text face, and the row says Script"
                ));
            }
            (3 | 4, Some(Letterform::Sans | Letterform::Serif | Letterform::Mono)) => {
                wrong.push(format!(
                    "{family}: byte 0 is {}, a hand or decorative face, and the row says {:?}",
                    panose[0],
                    form.unwrap_or(Letterform::Sans)
                ));
            }
            _ => {}
        }
        // Serif style, for a Latin text face: 2..=10 are serif
        // variants and 11..=15 are sans.
        if latin && panose[0] == 2 && panose[1] != 0 {
            let serif_like = (2..=10).contains(&panose[1]);
            match form {
                Some(Letterform::Serif) if !serif_like => wrong.push(format!(
                    "{family}: byte 1 is {}, a sans, and the row says Serif",
                    panose[1]
                )),
                Some(Letterform::Sans) if serif_like => wrong.push(format!(
                    "{family}: byte 1 is {}, a serif, and the row says Sans",
                    panose[1]
                )),
                _ => {}
            }
        }
        // Proportion, Latin only: 9 is monospaced.
        if latin {
            match (panose[3], form) {
                (9, Some(other)) if other != Letterform::Mono => wrong.push(format!(
                    "{family}: byte 3 is 9, monospaced, and the row says {other:?}"
                )),
                (stated, Some(Letterform::Mono)) if stated != 0 && stated != 9 => {
                    wrong.push(format!(
                        "{family}: byte 3 is {stated}, not monospaced, and the row says Mono"
                    ));
                }
                _ => {}
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Every face in the catalogue has somewhere to fall back to, and
/// the face it falls back to is one of its own kind.
///
/// The sweep rather than a list: a row added with the wrong script
/// or the wrong letterform is caught here whoever adds it.
#[test]
fn every_face_falls_back_to_its_own_kind() {
    for (family, _) in known_metric_fonts() {
        let near = nearest_sibling(family)
            .unwrap_or_else(|| panic!("{family} has nothing to fall back to"));
        assert_eq!(
            (script_of_family(&near), letterform_of_family(&near)),
            (script_of_family(family), letterform_of_family(family)),
            "{family} would be set in {near}"
        );
    }
}

/// A family the catalogue does not hold has no pool: nothing is
/// known about what it sets.
#[test]
fn an_uncatalogued_family_has_no_siblings() {
    assert_eq!(script_of_family("A Face Nobody Has"), None);
    assert_eq!(metric_siblings_of("A Face Nobody Has").count(), 0);
}

#[test]
fn inter_display_is_its_own_face() {
    let display = metric_for_family("Inter Display").expect("Inter Display in catalogue");
    let text = metric_for_family("Inter").expect("Inter in catalogue");
    // The two optical sizes share a cap height and part on the
    // x-height, so a cap bar measured from one is right for the
    // other and a wrap measured from one is not.
    assert!((display.cap_height_ratio - text.cap_height_ratio).abs() < 1e-6);
    assert!(display.x_height_ratio < text.x_height_ratio);
    assert!(display.avg_advance_ratio < text.avg_advance_ratio);
}

#[test]
fn known_catalogue_has_at_least_60_entries() {
    // Sanity check that the static DB covers a wide array of
    // typefaces - Microsoft, Apple, Adobe, Google, Liberation.
    let count = known_metric_fonts().count();
    assert!(count >= 60, "catalogue too small: {count} entries");
}

// T1 (KDD-9): effective_ascender_ratio reflects the value that
// ttf_parser::Face::ascender() returns. For DejaVuSans.ttf this
// should be a positive ratio well within (0, 1.5].
#[test]
fn from_face_effective_ascender_ratio_is_positive() {
    let font_data = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testing/fixtures/fonts/DejaVuSans.ttf"
    ))
    .expect("DejaVuSans.ttf not found in the crate's fonts/ folder");
    let face = ttf_parser::Face::parse(&font_data, 0).expect("parse DejaVuSans");
    let mv = FontMetricVector::from_face(&face).expect("metric vector from DejaVuSans");
    assert!(
        mv.effective_ascender_ratio > 0.0 && mv.effective_ascender_ratio <= 1.5,
        "unexpected effective_ascender_ratio: {}",
        mv.effective_ascender_ratio
    );
    assert!(
        mv.effective_descender_ratio > 0.0,
        "unexpected effective_descender_ratio: {}",
        mv.effective_descender_ratio
    );
}

// Verify the field name rename: the struct literal compiles with the
// new names and the old names are gone.
#[test]
fn effective_ascender_ratio_field_exists_on_struct() {
    let v = FontMetricVector {
        panose: None,
        weight: 400,
        italic_angle: 0.0,
        effective_ascender_ratio: 0.9,
        effective_descender_ratio: 0.25,
        x_height_ratio: 0.5,
        cap_height_ratio: 0.7,
        avg_advance_ratio: 0.5,
    };
    assert!((v.effective_ascender_ratio - 0.9).abs() < 1e-6);
    assert!((v.effective_descender_ratio - 0.25).abs() < 1e-6);
}

//! Colour transforms as PowerPoint draws them.
//!
//! Every colour below was read from PowerPoint 16.113.4 for Mac: one
//! rectangle per base colour and transform, saved as PDF, its fill read from
//! the page (`testing/powerpoint-probes/vrt-variants`, `colour-transforms`).

use slideglance_color::{
    ColorTransform, PerMille, ResolvedColor, Rgb, TransformKind, apply_color_transforms,
};

fn rgb(hex: u32) -> Rgb {
    let [_, r, g, b] = hex.to_be_bytes();
    Rgb::new(r, g, b)
}

/// `t` with its transforms written in the order `kinds` names.
fn written(mut t: ColorTransform, kinds: &[TransformKind]) -> ColorTransform {
    for &k in kinds {
        t.order.push(k);
    }
    t
}

/// Each transform and, for each base colour, the colour PowerPoint drew.
fn measured() -> Vec<(ColorTransform, &'static [(u32, u32)])> {
    vec![
        // <a:redMod val="50000"/>
        (
            ColorTransform {
                red_mod: Some(PerMille::new(50000)),
                ..ColorTransform::default()
            },
            &[
                (0x336699, 0x236699),
                (0xC0504D, 0x8C504D),
                (0x9BBB59, 0x71BB59),
                (0x4F81BD, 0x3881BD),
                (0xF79646, 0xB69646),
                (0x808080, 0x5C8080),
                (0x1F1F1F, 0x141F1F),
                (0xE6E6E6, 0xA9E6E6),
                (0x00FF80, 0x00FF80),
                (0xFF0000, 0xBC0000),
            ],
        ),
        // <a:redMod val="200000"/>
        (
            ColorTransform {
                red_mod: Some(PerMille::new(200000)),
                ..ColorTransform::default()
            },
            &[
                (0x336699, 0x496699),
                (0xC0504D, 0xFF504D),
                (0x9BBB59, 0xD4BB59),
                (0x4F81BD, 0x6E81BD),
                (0xF79646, 0xFF9646),
                (0x808080, 0xB08080),
                (0x1F1F1F, 0x2E1F1F),
                (0xE6E6E6, 0xFFE6E6),
                (0x00FF80, 0x00FF80),
                (0xFF0000, 0xFF0000),
            ],
        ),
        // <a:greenMod val="150000"/>
        (
            ColorTransform {
                green_mod: Some(PerMille::new(150000)),
                ..ColorTransform::default()
            },
            &[
                (0x336699, 0x337B99),
                (0xC0504D, 0xC0614D),
                (0x9BBB59, 0x9BE059),
                (0x4F81BD, 0x4F9BBD),
                (0xF79646, 0xF7B446),
                (0x808080, 0x809A80),
                (0x1F1F1F, 0x1F271F),
                (0xE6E6E6, 0xE6FFE6),
                (0x00FF80, 0x00FF80),
                (0xFF0000, 0xFF0000),
            ],
        ),
        // <a:blueMod val="70000"/>
        (
            ColorTransform {
                blue_mod: Some(PerMille::new(70000)),
                ..ColorTransform::default()
            },
            &[
                (0x336699, 0x336682),
                (0xC0504D, 0xC05040),
                (0x9BBB59, 0x9BBB4B),
                (0x4F81BD, 0x4F81A1),
                (0xF79646, 0xF7963A),
                (0x808080, 0x80806C),
                (0x1F1F1F, 0x1F1F19),
                (0xE6E6E6, 0xE6E6C4),
                (0x00FF80, 0x00FF6C),
                (0xFF0000, 0xFF0000),
            ],
        ),
        // <a:redOff val="20000"/>
        (
            ColorTransform {
                red_off: Some(PerMille::new(20000)),
                ..ColorTransform::default()
            },
            &[
                (0x336699, 0x856699),
                (0xC0504D, 0xDE504D),
                (0x9BBB59, 0xC0BB59),
                (0x4F81BD, 0x9081BD),
                (0xF79646, 0xFF9646),
                (0x808080, 0xAD8080),
                (0x1F1F1F, 0x7F1F1F),
                (0xE6E6E6, 0xFEE6E6),
                (0x00FF80, 0x7CFF80),
                (0xFF0000, 0xFF0000),
            ],
        ),
        // <a:redOff val="-20000"/>
        (
            ColorTransform {
                red_off: Some(PerMille::new(-20000)),
                ..ColorTransform::default()
            },
            &[
                (0x336699, 0x006699),
                (0xC0504D, 0x9B504D),
                (0x9BBB59, 0x64BB59),
                (0x4F81BD, 0x0081BD),
                (0xF79646, 0xDE9646),
                (0x808080, 0x228080),
                (0x1F1F1F, 0x001F1F),
                (0xE6E6E6, 0xCAE6E6),
                (0x00FF80, 0x00FF80),
                (0xFF0000, 0xE70000),
            ],
        ),
        // <a:red val="50000"/>
        (
            ColorTransform {
                red: Some(PerMille::new(50000)),
                ..ColorTransform::default()
            },
            &[
                (0x336699, 0xBC6699),
                (0xC0504D, 0xBC504D),
                (0x9BBB59, 0xBCBB59),
                (0x4F81BD, 0xBC81BD),
                (0xF79646, 0xBC9646),
                (0x808080, 0xBC8080),
                (0x1F1F1F, 0xBC1F1F),
                (0xE6E6E6, 0xBCE6E6),
                (0x00FF80, 0xBCFF80),
                (0xFF0000, 0xBC0000),
            ],
        ),
        // <a:green val="0"/>
        (
            ColorTransform {
                green: Some(PerMille::new(0)),
                ..ColorTransform::default()
            },
            &[
                (0x336699, 0x330099),
                (0xC0504D, 0xC0004D),
                (0x9BBB59, 0x9B0059),
                (0x4F81BD, 0x4F00BD),
                (0xF79646, 0xF70046),
                (0x808080, 0x800080),
                (0x1F1F1F, 0x1F001F),
                (0xE6E6E6, 0xE600E6),
                (0x00FF80, 0x000080),
                (0xFF0000, 0xFF0000),
            ],
        ),
        // <a:inv/>
        (
            ColorTransform {
                inv: true,
                ..ColorTransform::default()
            },
            &[
                (0x336699, 0xFBEFD7),
                (0xC0504D, 0xB7F6F6),
                (0x9BBB59, 0xD6BCF3),
                (0x4F81BD, 0xF6E5BA),
                (0xF79646, 0x4BD9F8),
                (0x808080, 0xE5E5E5),
                (0x1F1F1F, 0xFDFDFD),
                (0xE6E6E6, 0x7E7E7E),
                (0x00FF80, 0xFF00E5),
                (0xFF0000, 0x00FFFF),
            ],
        ),
        // <a:gray/>
        (
            ColorTransform {
                gray: true,
                ..ColorTransform::default()
            },
            &[
                (0x336699, 0x5F5F5F),
                (0xC0504D, 0x686868),
                (0x9BBB59, 0xADADAD),
                (0x4F81BD, 0x7B7B7B),
                (0xF79646, 0xA5A5A5),
                (0x808080, 0x808080),
                (0x1F1F1F, 0x1F1F1F),
                (0xE6E6E6, 0xE6E6E6),
                (0x00FF80, 0xC0C0C0),
                (0xFF0000, 0x363636),
            ],
        ),
        // <a:comp/>
        (
            ColorTransform {
                comp: true,
                ..ColorTransform::default()
            },
            &[
                (0x336699, 0x996633),
                (0xC0504D, 0x4DBDC0),
                (0x9BBB59, 0x7959BB),
                (0x4F81BD, 0xBD8B4F),
                (0xF79646, 0x46A7F7),
                (0x808080, 0x808080),
                (0x1F1F1F, 0x1F1F1F),
                (0xE6E6E6, 0xE6E6E6),
                (0x00FF80, 0xFF007F),
                (0xFF0000, 0x00FFFF),
            ],
        ),
        // <a:redMod val="150000"/><a:lumMod val="70000"/>
        (
            written(
                ColorTransform {
                    lum_mod: Some(PerMille::new(70000)),
                    red_mod: Some(PerMille::new(150000)),
                    ..ColorTransform::default()
                },
                &[TransformKind::RedMod, TransformKind::LumMod],
            ),
            &[
                (0x336699, 0x2C476B),
                (0xC0504D, 0xBC1E1B),
                (0x9BBB59, 0x888938),
                (0x4F81BD, 0x3B588D),
                (0xF79646, 0xE46200),
                (0x808080, 0x6E5757),
                (0x1F1F1F, 0x1B1616),
                (0xE6E6E6, 0xFF5555),
                (0x00FF80, 0x00B35A),
                (0xFF0000, 0xB30000),
            ],
        ),
        // <a:inv/><a:lumMod val="70000"/>
        (
            written(
                ColorTransform {
                    inv: true,
                    lum_mod: Some(PerMille::new(70000)),
                    ..ColorTransform::default()
                },
                &[TransformKind::Inv, TransformKind::LumMod],
            ),
            &[
                (0x336699, 0xEFBE57),
                (0xC0504D, 0x44E7E9),
                (0x9BBB59, 0x924EE0),
                (0x4F81BD, 0xE7B947),
                (0xF79646, 0x08B4D9),
                (0x808080, 0xA0A0A0),
                (0x1F1F1F, 0xB1B1B1),
                (0xE6E6E6, 0x585858),
                (0x00FF80, 0xB300A0),
                (0xFF0000, 0x00B3B3),
            ],
        ),
        // <a:lumMod val="70000"/><a:redMod val="150000"/>
        (
            written(
                ColorTransform {
                    lum_mod: Some(PerMille::new(70000)),
                    red_mod: Some(PerMille::new(150000)),
                    ..ColorTransform::default()
                },
                &[TransformKind::LumMod, TransformKind::RedMod],
            ),
            &[
                (0x336699, 0x2D476B),
                (0xC0504D, 0xA73431),
                (0x9BBB59, 0x868938),
                (0x4F81BD, 0x3F5A88),
                (0xF79646, 0xFE6509),
                (0x808080, 0x6D5A5A),
                (0x1F1F1F, 0x1C1616),
                (0xE6E6E6, 0xC1A1A1),
                (0x00FF80, 0x00B35A),
                (0xFF0000, 0xD60000),
            ],
        ),
        // <a:gamma/>
        (
            ColorTransform {
                gamma: true,
                ..ColorTransform::default()
            },
            &[
                (0x336699, 0x7CAACB),
                (0xC0504D, 0xE19895),
                (0x9BBB59, 0xCDDE9F),
                (0x4F81BD, 0x97BDDF),
                (0xF79646, 0xFBCA8F),
                (0x808080, 0xBCBCBC),
                (0x1F1F1F, 0x626262),
                (0xE6E6E6, 0xF4F4F4),
                (0x00FF80, 0x00FFBC),
                (0xFF0000, 0xFF0000),
            ],
        ),
        // <a:invGamma/>
        (
            ColorTransform {
                inv_gamma: true,
                ..ColorTransform::default()
            },
            &[
                (0x336699, 0x082251),
                (0xC0504D, 0x861413),
                (0x9BBB59, 0x547F19),
                (0x4F81BD, 0x143882),
                (0xF79646, 0xED4E10),
                (0x808080, 0x373737),
                (0x1F1F1F, 0x030303),
                (0xE6E6E6, 0xCACACA),
                (0x00FF80, 0x00FF37),
                (0xFF0000, 0xFF0000),
            ],
        ),
        // <a:blue val="100000"/><a:blueOff val="-30000"/>
        (
            ColorTransform {
                blue: Some(PerMille::new(100000)),
                blue_off: Some(PerMille::new(-30000)),
                ..ColorTransform::default()
            },
            &[
                (0x336699, 0x3366DA),
                (0xC0504D, 0xC050DA),
                (0x9BBB59, 0x9BBBDA),
                (0x4F81BD, 0x4F81DA),
                (0xF79646, 0xF796DA),
                (0x808080, 0x8080DA),
                (0x1F1F1F, 0x1F1FDA),
                (0xE6E6E6, 0xE6E6DA),
                (0x00FF80, 0x00FFDA),
                (0xFF0000, 0xFF00DA),
            ],
        ),
    ]
}

#[test]
fn every_measured_colour_is_drawn_as_powerpoint_drew_it() {
    let mut wrong = Vec::new();
    for (transform, colours) in measured() {
        for &(base, drawn) in colours {
            let out = apply_color_transforms(ResolvedColor::opaque(rgb(base)), &transform).rgb;
            if out != rgb(drawn) {
                wrong.push(format!(
                    "{base:06X} {transform:?}: {out:?}, PowerPoint {drawn:06X}"
                ));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong:
{}",
        wrong.len(),
        wrong.join(
            "
"
        )
    );
}

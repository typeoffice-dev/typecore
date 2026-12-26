//! The lines of the faces a deck names, for the free faces that stand in for them.
//!
//! A free face made to the widths of another is not made to its underline: Liberation Sans Bold
//! states the top of its line on the baseline, where Arial Bold states it a tenth of the em down.

use crate::opentype::FontFace;

/// The figures a face states for its lines, in 2048ths of the em.
struct Stated {
    /// How far below the baseline the top of the underline lies.
    underline_top: f64,
    underline_thickness: f64,
    /// How far above the baseline the top of the strikethrough lies.
    strike_top: f64,
    strike_thickness: f64,
}

const fn stated(underline: (f64, f64), strike: (f64, f64)) -> Stated {
    Stated {
        underline_top: underline.0,
        underline_thickness: underline.1,
        strike_top: strike.0,
        strike_thickness: strike.1,
    }
}

/// Each standing-in family with the figures of the face it stands for, regular and bold; the
/// slanted faces of a family state those of the upright ones.
const STAND_INS: [(&str, Stated, Stated); 5] = [
    // Calibri.
    (
        "Carlito",
        stated((232.0, 134.0), (512.0, 134.0)),
        stated((232.0, 134.0), (512.0, 186.0)),
    ),
    // Cambria.
    (
        "Caladea",
        stated((125.0, 116.0), (510.0, 102.0)),
        stated((105.0, 156.0), (510.0, 102.0)),
    ),
    // Arial.
    (
        "Liberation Sans",
        stated((217.0, 150.0), (530.0, 102.0)),
        stated((217.0, 215.0), (530.0, 102.0)),
    ),
    // Times New Roman.
    (
        "Liberation Serif",
        stated((223.0, 100.0), (530.0, 102.0)),
        stated((223.0, 195.0), (530.0, 102.0)),
    ),
    // Courier New.
    (
        "Liberation Mono",
        stated((477.0, 84.0), (530.0, 102.0)),
        stated((477.0, 205.0), (530.0, 102.0)),
    ),
];

/// The lines of the face `face` stands in for, as shares of the em; `None` for a face that stands
/// in for none.
pub(super) fn stood_in_for(face: &FontFace, bold: bool) -> Option<StoodInFor> {
    let family = face.family_name()?;
    let (_, regular, heavy) = STAND_INS.iter().find(|(name, ..)| *name == family)?;
    let of = if bold { heavy } else { regular };
    let share = |units: f64| units / 2048.0;
    Some(StoodInFor {
        underline: (share(of.underline_top), share(of.underline_thickness)),
        strike: (share(of.strike_top), share(of.strike_thickness)),
    })
}

/// The top and the thickness of a face's underline and of its strikethrough, as shares of the em.
pub(super) struct StoodInFor {
    pub(super) underline: (f64, f64),
    pub(super) strike: (f64, f64),
}

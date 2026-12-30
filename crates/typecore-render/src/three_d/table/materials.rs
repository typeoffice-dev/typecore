//! The material rows, fitted by `testing/powerpoint-probes/three-d-scenes`
//! on PowerPoint for Mac 16.114.

use typecore_model::schema::a::PresetMaterialType as M;

use super::{Coverage, Edge, Lobe, MaterialRow};

const fn l(strength: f64, exponent: f64) -> Lobe {
    Lobe { strength, exponent }
}

const fn edge(base: f64, rise: f64, power: f64, toward: f64) -> Edge {
    Edge {
        base,
        rise,
        power,
        toward,
    }
}

const fn material(
    material: M,
    diffuse: f64,
    ambient: f64,
    lobes: [Lobe; 2],
    half_vector: bool,
    edge: Edge,
) -> MaterialRow {
    MaterialRow {
        material,
        white: 0.0,
        diffuse,
        ambient,
        lobes,
        tint: 0.0,
        half_vector,
        edge,
        coverage: None,
    }
}

/// `row` for a surface whose fill is mixed with `white` of white before it is lit.
const fn whitened(mut row: MaterialRow, white: f64) -> MaterialRow {
    row.white = white;
    row
}

/// `row` with `tint` of its lobes' light added once more, times the colour it falls on.
const fn tinted(mut row: MaterialRow, tint: f64) -> MaterialRow {
    row.tint = tint;
    row
}

/// A translucent material: its row and its opacity `base + slope * |n . v|`.
#[allow(clippy::too_many_arguments)]
const fn translucent(
    material: M,
    diffuse: f64,
    ambient: f64,
    lobes: [Lobe; 2],
    half_vector: bool,
    edge: Edge,
    base: f64,
    slope: f64,
) -> MaterialRow {
    MaterialRow {
        material,
        white: 0.0,
        diffuse,
        ambient,
        lobes,
        tint: 0.0,
        half_vector,
        edge,
        coverage: Some(Coverage { base, slope }),
    }
}

/// How every material takes a rig's light, one row each. The opaque rows
/// are fitted by least squares under the rigs of [`super::RIGS`] jointly on an extruded disc's
/// sides seen from eight cameras (document `cylinder`), a grey and a blue
/// disc carrying a circle bevel seen straight on (document `discs`) and a
/// #4472C4 square seen from 25 views in front under `threePt`, `flat` and
/// `sunset` (document `fronts`). Per channel (root mean square, median over
/// the rigs) `matte`, `warmMatte`, `plastic`, `flat`, `softEdge`, `powder`
/// and `legacyPlastic` are within 1.6 levels on every instrument, `metal`,
/// `dkEdge` and `softmetal` within 3.1 and `legacyMetal` 3.7 on the discs.
/// The discs of `threePt`, `flat` and `sunset` under six rig turns
/// (document `rigrot3`), which no fit saw, are 0.9 to 2.8 off but
/// `softmetal` 3.2 and `dkEdge` 4.5.
///
/// `powder` is opaque. On a shape with a depth or a bevel its fill is mixed
/// by half with white and then lit as a shape of no depth at all is lit
/// ([`SHEETS`]): straight on, under every rig, #808080, #4472C4 and #964305
/// come out as #C0C0C0, #A2B9E2 and #CBA182 would on a sheet (document
/// `lit-faces`), and the depth, the bevel's size and the rig's turn change
/// nothing. Toward a grazing view the lit colour is mixed on toward white
/// that no light dims.
///
/// The current materials' lobes peak where the light's reflection meets
/// the eye, the legacy materials' halfway between the light and the eye
/// (`legacyPlastic` on the sides: 22.1 levels off for the worst rig the
/// first way, 1.1 the second). Toward a grazing view `metal` whitens by
/// about `(1 - n . v)^4` and `softEdge` by `(1 - n . v)^4.4`, and `dkEdge`
/// darkens by `(1 - n . v)^2` and `flat` by `(1 - n . v)^4`; `flat` takes
/// no light at all.
///
/// `clear` and `translucentPowder` are translucent (document `tdiscs`, a disc
/// of every rig in each): PowerPoint's picture of them carries an opacity
/// that depends on the surface's turn from the eye alone, the same under
/// every rig and at every depth, `1.001 - 0.903 (n . v)` for `clear` and
/// `0.703 (n . v) - 0.004` for `translucentPowder`, within 0.42 and 0.39
/// levels of 255 per pixel. Their rows are fitted on those discs and the `fronts`
/// squares to the colour under that opacity, the specular light added
/// over it: what the colour and opacity show over any page
/// (premultiplied, per channel, median over the rigs) is within 0.9
/// levels on the discs and 0.9 on the squares for `clear`, and 0.7 and 0.7
/// for `translucentPowder`.
#[rustfmt::skip]
pub(crate) static MATERIALS: &[MaterialRow] = &[
    material(M::Matte, 0.9992, -0.0059, [l(0.00, 500.00), l(0.13, 0.50)], false, edge(0.0000, 0.0000, 1.000, 0.0)),
    material(M::WarmMatte, 0.9991, -0.0060, [l(75.35, 8.03), l(0.14, 500.00)], false, edge(0.0000, 0.0000, 1.000, 0.0)),
    material(M::Plastic, 0.9994, -0.0060, [l(149.53, 11.91), l(2.39, 500.00)], false, edge(0.0000, 0.0000, 1.000, 0.0)),
    material(M::Softmetal, 0.9995, -0.0053, [l(173.24, 7.74), l(0.00, 500.00)], false, edge(0.0000, 0.0000, 1.000, 0.0)),
    material(M::LegacyPlastic, 0.9992, -0.0061, [l(251.20, 31.83), l(2.58, 500.00)], true, edge(0.0000, 0.0000, 1.000, 0.0)),
    material(M::LegacyMetal, 0.6683, -0.0062, [l(116.66, 31.22), l(0.00, 62.15)], true, edge(0.0000, 0.0000, 1.000, 0.0)),
    material(M::Metal, 0.9917, -0.0030, [l(311.25, 11.78), l(0.00, 488.63)], false, edge(0.0000, 0.9672, 4.001, 263.1)),
    material(M::Flat, 0.0001, 0.9954, [l(13.77, 500.00), l(189.79, 45.88)], false, edge(0.0000, 0.9967, 3.974, -2.7)),
    material(M::DkEdge, 0.9930, -0.0030, [l(271.42, 32.02), l(227.57, 500.00)], false, edge(0.0000, 1.0008, 2.026, -1.9)),
    material(M::SoftEdge, 0.9964, -0.0007, [l(246.17, 32.83), l(6.99, 500.00)], false, edge(0.0000, 1.2631, 4.364, 253.9)),
    translucent(M::Clear, 0.9914, -0.0156, [l(145.22, 19.40), l(0.00, 271.73)], false, edge(0.0000, 1.6506, 9.640, 5.0), 1.001, -0.903),
    whitened(material(M::Powder, 0.9984, -0.0077, [l(81.51, 10.05), l(0.00, 500.00)], true, edge(0.0000, 0.9667, 1.963, 260.0)), 0.4932),
    translucent(M::TranslucentPowder, 1.0002, -0.0103, [l(75.02, 10.06), l(0.41, 500.00)], true, edge(0.0000, 1.0003, 2.027, 248.1), -0.004, 0.703),
];

/// The rows of the materials PowerPoint lights otherwise on a shape with no
/// depth at all (no extrusion and no bevel; a bevel alone counts as
/// depth), fitted on a #808080 and a #4472C4 2 in square of no depth seen
/// from eleven views under `threePt` and straight on or from (30, 45)
/// under `flat`, `sunset`, `harsh`, `soft` and `balanced` (documents `zdepth`
/// and `zdepth2`), with the `sheets` squares for the translucent ones and
/// the `lit-faces` squares of every rig for `powder`. Such
/// a face takes no mix toward a grey as it turns from the eye: #808080
/// `powder` straight on drew 180 where any depth drew 246 (`matte` 133
/// and a lobe of 47), `translucentPowder` from (0, 60) 160 where a 6 pt
/// extrusion drew 189, `metal` from (60, 0) 198 against 241 and `softEdge`
/// from (0, 60) 133 against 140; `legacyMetal`'s lobes are stronger, 209
/// from (-45, 0) against 167. Per channel (largest per case, mean over
/// the cases) `powder` is 1.0 levels off and 4.2 at worst,
/// `translucentPowder` 1.1 (premultiplied), `softEdge` 0.6, `metal` 1.7
/// and 4.0 from the steep views (13.9 at worst), `legacyMetal` 1.6 and
/// 4.3 (17.6). Every other material draws the same with and without depth
/// within 2.6 levels (`clear` premultiplied).
#[rustfmt::skip]
pub(crate) static SHEETS: &[MaterialRow] = &[
    material(M::Powder, 1.0005, -0.0116, [l(73.84, 9.89), l(5.19, 33.09)], true, edge(0.0000, 0.0000, 1.000, 0.0)),
    translucent(M::TranslucentPowder, 0.9191, 0.0629, [l(7.00, 9.96), l(69.40, 9.96)], true, edge(0.0000, 0.0000, 1.000, 0.0), -0.004, 0.703),
    material(M::Metal, 0.9712, 0.0279, [l(171.30, 10.77), l(3000.00, 500.00)], false, edge(0.0000, 0.0000, 1.000, 0.0)),
    material(M::SoftEdge, 0.9928, 0.0035, [l(0.05, 0.50), l(248.09, 34.24)], false, edge(0.0000, 0.0000, 1.000, 0.0)),
    material(M::LegacyMetal, 0.6538, 0.0144, [l(77.66, 31.96), l(106.28, 31.96)], true, edge(0.0000, 0.0000, 1.000, 0.0)),
];

/// The rows of the materials PowerPoint lights on a solid painted with more than one colour neither
/// as on one colour nor as [`SHEETS`] holds them. On a picture of flat colours raised by a `circle`
/// bevel of 15 by 7.5 pt under `threePt` (`testing/powerpoint-probes/three-d-kinds`, `pictures`)
/// `metal` added 0.83 of the light `plastic` adds everywhere across the bevel, and 0.95 of that
/// times the colour besides.
#[rustfmt::skip]
pub(crate) static PAINTED: &[MaterialRow] = &[
    tinted(material(M::Metal, 0.9917, -0.0030, [l(124.00, 11.91), l(0.00, 500.00)], false, edge(0.0000, 0.0000, 1.000, 0.0)), 0.95),
];

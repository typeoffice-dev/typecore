//! The guide formulas of `a:avLst` and `a:gdLst` (ECMA-376 Part 1 §20.1.9.11), the
//! built-in guide variables, and the arcs `a:arcTo` draws.

use std::collections::BTreeMap;
use std::f64::consts::PI;

/// Built-in OOXML guide variables for a `w`×`h` shape.
#[must_use]
pub(crate) fn builtin_variables(w: f64, h: f64) -> BTreeMap<String, f64> {
    let mut vars = BTreeMap::new();
    vars.insert("w".into(), w);
    vars.insert("h".into(), h);
    vars.insert("l".into(), 0.0);
    vars.insert("t".into(), 0.0);
    vars.insert("r".into(), w);
    vars.insert("b".into(), h);
    vars.insert("wd2".into(), w / 2.0);
    vars.insert("hd2".into(), h / 2.0);
    vars.insert("hc".into(), w / 2.0);
    vars.insert("vc".into(), h / 2.0);
    vars.insert("wd3".into(), w / 3.0);
    vars.insert("hd3".into(), h / 3.0);
    vars.insert("wd4".into(), w / 4.0);
    vars.insert("hd4".into(), h / 4.0);
    vars.insert("wd5".into(), w / 5.0);
    vars.insert("hd5".into(), h / 5.0);
    vars.insert("wd6".into(), w / 6.0);
    vars.insert("hd6".into(), h / 6.0);
    vars.insert("wd8".into(), w / 8.0);
    vars.insert("hd8".into(), h / 8.0);
    vars.insert("wd10".into(), w / 10.0);
    vars.insert("hd10".into(), h / 10.0);
    vars.insert("wd12".into(), w / 12.0);
    vars.insert("hd12".into(), h / 12.0);
    vars.insert("wd32".into(), w / 32.0);
    vars.insert("hd32".into(), h / 32.0);
    let ss = w.min(h);
    let ls = w.max(h);
    vars.insert("ss".into(), ss);
    vars.insert("ls".into(), ls);
    vars.insert("ssd2".into(), ss / 2.0);
    vars.insert("ssd4".into(), ss / 4.0);
    vars.insert("ssd6".into(), ss / 6.0);
    vars.insert("ssd8".into(), ss / 8.0);
    vars.insert("ssd16".into(), ss / 16.0);
    vars.insert("ssd32".into(), ss / 32.0);
    // OOXML angle constants in 60000ths-of-a-degree.
    vars.insert("cd2".into(), 10_800_000.0);
    vars.insert("cd3".into(), 7_200_000.0);
    vars.insert("cd4".into(), 5_400_000.0);
    vars.insert("cd8".into(), 2_700_000.0);
    vars.insert("3cd4".into(), 16_200_000.0);
    vars.insert("3cd8".into(), 8_100_000.0);
    vars.insert("5cd8".into(), 13_500_000.0);
    vars.insert("7cd8".into(), 18_900_000.0);
    vars
}

fn resolve(token: Option<&&str>, vars: &BTreeMap<String, f64>) -> f64 {
    let Some(t) = token else { return 0.0 };
    if let Ok(num) = t.parse::<f64>() {
        return num;
    }
    vars.get(*t).copied().unwrap_or(0.0)
}

/// Evaluates an OOXML guide formula string, returning the numeric result.
///
/// Supported operators (per ECMA-376 §20.1.9.11):
/// `val` / `+-` / `*\/` / `+\/` / `sin` / `cos` / `tan` / `at2` / `sqrt` /
/// `min` / `max` / `abs` / `pin` / `mod` (3D length) / `cat2` / `sat2` /
/// `?:`. Unknown operators return `0` to match the spec.
///
/// Results are not rounded: `mathMultiply` takes `sin 1 a` and
/// `cos 1 a` as the arms' direction, and PowerPoint draws its cross along
/// the box's diagonals (preset-shapes.pptx slide 11), which a whole-number
/// sine of 0 or 1 cannot; `textArchDownPour` and its kin take a ratio as
/// `*/ adval2 1 100000` and scale by it, which rounding to whole units
/// would collapse to zero.
#[must_use]
pub(crate) fn evaluate_formula(fmla: &str, vars: &BTreeMap<String, f64>) -> f64 {
    let tokens: Vec<&str> = fmla.split_whitespace().collect();
    let Some(&op) = tokens.first() else {
        return 0.0;
    };

    let arg = |i: usize| resolve(tokens.get(i), vars);

    match op {
        "val" => arg(1),
        "+-" => arg(1) + arg(2) - arg(3),
        // `*/ x y z` divides first: x · (y / z) in double. `*/ 207 w 5888` in a box 3,657,600
        // wide stands at 128,587 EMU, where x · y / z, exactly 128,587.5, would round to
        // 128,588 (measured in PowerPoint 16.114). A divisor of 0 leaves x · y.
        "*/" => {
            let denom = arg(3);
            let denom = if denom == 0.0 { 1.0 } else { denom };
            arg(1) * (arg(2) / denom)
        }
        "+/" => {
            let denom = arg(3);
            let denom = if denom == 0.0 { 1.0 } else { denom };
            (arg(1) + arg(2)) / denom
        }
        "sin" => arg(1) * libm::sin(arg(2) / 60_000.0 * PI / 180.0),
        "cos" => arg(1) * libm::cos(arg(2) / 60_000.0 * PI / 180.0),
        "tan" => arg(1) * libm::tan(arg(2) / 60_000.0 * PI / 180.0),
        "at2" => libm::atan2(arg(2), arg(1)) * (180.0 / PI) * 60_000.0,
        // PowerPoint takes the root of a negative argument's magnitude:
        // `curvedDownArrow` with every adjust value at 100,000 reaches
        // `sqrt -14400` in a 220 by 150 box, and PowerPoint starts its
        // inner curve 50 units above the box (preset-shapes.pptx slide
        // 30), where the root of 14,400 puts it.
        "sqrt" => arg(1).abs().sqrt(),
        "min" => arg(1).min(arg(2)),
        "max" => arg(1).max(arg(2)),
        "abs" => arg(1).abs(),
        "pin" => {
            let lo = arg(1);
            let val = arg(2);
            let hi = arg(3);
            lo.max(hi.min(val))
        }
        "mod" => {
            let a = arg(1);
            let b = arg(2);
            let c = arg(3);
            (a * a + b * b + c * c).sqrt()
        }
        "cat2" => {
            let a = arg(1);
            let b = arg(2);
            let c = arg(3);
            a * libm::cos(libm::atan2(c, b))
        }
        "sat2" => {
            let a = arg(1);
            let b = arg(2);
            let c = arg(3);
            a * libm::sin(libm::atan2(c, b))
        }
        "?:" => {
            if arg(1) > 0.0 {
                arg(2)
            } else {
                arg(3)
            }
        }
        _ => 0.0,
    }
}

/// Resolves a path coordinate reference: numeric literal stays as-is,
/// otherwise the guide variable is looked up. Returns `0.0` for unknown
/// guides, since ECMA-376 leaves an unresolved guide with no defined value.
#[must_use]
pub(crate) fn resolve_value(value: &str, vars: &BTreeMap<String, f64>) -> f64 {
    if let Ok(n) = value.parse::<f64>() {
        return n;
    }
    vars.get(value).copied().unwrap_or(0.0)
}

/// One elliptical arc segment an `<a:arcTo>` resolves to, in the units of
/// the path it belongs to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArcSegment {
    /// Horizontal radius.
    pub rx: f64,
    /// Vertical radius.
    pub ry: f64,
    /// The segment swings through more than half a turn.
    pub large: bool,
    /// The segment swings clockwise (positive angles on a y-down page).
    pub sweep: bool,
    /// Where the segment ends.
    pub end: (f64, f64),
}

/// The parametric angle, in radians, of the point an `arcTo` visual angle
/// (60,000ths of a degree) names on an ellipse of radii `wr` and `hr`,
/// continuous across turns so that differences keep their winding.
pub(crate) fn parametric(angle: f64, wr: f64, hr: f64) -> f64 {
    let theta = angle / 60_000.0 * PI / 180.0;
    // An ellipse flattened to a segment has no visual angle to convert,
    // and the point moves along the segment by the angle's own cosine:
    // PowerPoint draws `leftBracket` at `adj` 0 with its two arcs running
    // the full width of the box along the bottom and the top edges
    // (preset-shapes.pptx slide 21).
    if wr == 0.0 || hr == 0.0 {
        return theta;
    }
    let t = libm::atan2(wr * libm::sin(theta), hr * libm::cos(theta));
    t + 2.0 * PI * ((theta - t) / (2.0 * PI)).round()
}

/// One full turn in 60,000ths of a degree.
const FULL_TURN: f64 = 21_600_000.0;

/// An `a:arcTo`'s start and swing angles as PowerPoint draws them: the start taken modulo a full
/// turn, which names the same direction, and the swing held to one full turn either way.
/// PowerPoint 16.114 draws an arc swinging 420, 450 or 810 degrees, or minus 420 or 450, as one
/// full turn that ends where it began (`testing/powerpoint-probes/arc-over-turn`). `None` for an
/// arc that draws nothing: a non-finite angle or radius, no radius, or no swing.
pub(crate) fn drawn_arc(wr: f64, hr: f64, st: f64, sw: f64) -> Option<(f64, f64)> {
    let finite = [wr, hr, st, sw].iter().all(|v| v.is_finite());
    if !finite || (wr == 0.0 && hr == 0.0) || sw == 0.0 {
        return None;
    }
    Some((libm::fmod(st, FULL_TURN), sw.clamp(-FULL_TURN, FULL_TURN)))
}

/// `<a:arcTo>` from `pen`: radii `wr` and `hr`, start and swing angles
/// `st` and `sw` in 60,000ths of a degree, held as [`drawn_arc`] says. The angles are visual,
/// the angle of the ray from the ellipse's centre, which is what PowerPoint
/// draws: the `cloud` preset's first arc ends where PowerPoint 16.113 for
/// Mac ended it only under this reading. A swing of a full turn is
/// split in two, since one SVG arc whose ends meet draws nothing.
#[must_use]
pub(crate) fn arc_segments(pen: (f64, f64), wr: f64, hr: f64, st: f64, sw: f64) -> Vec<ArcSegment> {
    let Some((st, sw)) = drawn_arc(wr, hr, st, sw) else {
        return Vec::new();
    };
    let t1 = parametric(st, wr, hr);
    let t2 = parametric(st + sw, wr, hr);
    let centre = (pen.0 - wr * libm::cos(t1), pen.1 - hr * libm::sin(t1));
    let at = |t: f64| (centre.0 + wr * libm::cos(t), centre.1 + hr * libm::sin(t));
    let dt = t2 - t1;
    let sweep = dt > 0.0;
    if dt.abs() >= 2.0 * PI - 1e-9 {
        let mid = t1 + dt / 2.0;
        return vec![
            ArcSegment {
                rx: wr.abs(),
                ry: hr.abs(),
                large: (dt / 2.0).abs() > PI,
                sweep,
                end: at(mid),
            },
            ArcSegment {
                rx: wr.abs(),
                ry: hr.abs(),
                large: (dt / 2.0).abs() > PI,
                sweep,
                end: at(t2),
            },
        ];
    }
    vec![ArcSegment {
        rx: wr.abs(),
        ry: hr.abs(),
        large: dt.abs() > PI,
        sweep,
        end: at(t2),
    }]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// FNV-1a over the bits of `values`.
    fn fnv(values: impl IntoIterator<Item = f64>) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        for v in values {
            for byte in v.to_bits().to_le_bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(0x0100_0000_01b3);
            }
        }
        hash
    }

    #[test]
    fn a_multiply_divide_guide_divides_first() {
        // 207 · 3,657,600 / 5,888 is 128,587.5 exactly; 207 · (3,657,600 / 5,888) falls just
        // below it, as PowerPoint 16.114 draws the vertex at 128,587.
        let vars = builtin_variables(3_657_600.0, 2_286_000.0);
        let x = evaluate_formula("*/ 207 w 5888", &vars);
        assert!(x < 128_587.5, "{x}");
        assert_eq!(x.round(), 128_587.0);
        let y = evaluate_formula("*/ 161 h 736", &vars);
        assert_eq!(y.round(), 500_062.0, "{y}");
        assert_eq!(evaluate_formula("*/ 3 w 0", &vars), 3.0 * 3_657_600.0);
    }

    #[test]
    fn trigonometric_guides_and_arcs_take_libms_bits() {
        // Angles where macOS's own math library and libm give other bits (the sine
        // of 26 degrees, the cosine of 33.1, the tangent of 1.1): a call that went
        // back to std's float methods fails the pin here. The proof that every
        // target computes the same bits is the consistency run (testing/consistency).
        let vars = builtin_variables(914_400.0, 457_200.0);
        let mut values = Vec::new();
        for angle in ["1560000", "1986000", "1152000", "66000"] {
            for op in ["sin", "cos", "tan"] {
                values.push(evaluate_formula(&format!("{op} 50000 {angle}"), &vars));
            }
            values.push(evaluate_formula(
                &format!("cat2 50000 {angle} 30000"),
                &vars,
            ));
            values.push(evaluate_formula(
                &format!("sat2 50000 {angle} 30000"),
                &vars,
            ));
            let st: f64 = angle.parse().expect("a number");
            for seg in arc_segments((10.0, 20.0), 300.0, 170.0, st, 5_400_000.0) {
                values.extend([seg.rx, seg.ry, seg.end.0, seg.end.1]);
            }
        }
        values.push(evaluate_formula("at2 17000 31000", &vars));
        values.push(evaluate_formula("mod 3 4 5", &vars));
        assert_eq!(fnv(values), 0xe1087cef4910d45d, "the guides' bits moved");
    }
}

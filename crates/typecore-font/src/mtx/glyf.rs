//! The `glyf` table from Compact Table Format (sections 5.6 to 5.11 and 6): glyphs in
//! order with no `loca`, simple glyphs as point counts, flags and coordinate triplets
//! with the bounding box left to be computed, composite glyphs as they are, and each
//! glyph's instructions split into the values pushed first (block 2) and the rest
//! (block 3).

use super::reader::Reader;
use super::{MtxError, take};

/// `numContours` of a simple glyph that states its bounding box, followed by the real
/// count.
const BBOX_STATED: i16 = 0x7FFF;

// Composite glyph component flags (OpenType `glyf`).
const ARG_1_AND_2_ARE_WORDS: u16 = 0x0001;
const WE_HAVE_A_SCALE: u16 = 0x0008;
const MORE_COMPONENTS: u16 = 0x0020;
const WE_HAVE_AN_X_AND_Y_SCALE: u16 = 0x0040;
const WE_HAVE_A_TWO_BY_TWO: u16 = 0x0080;
const WE_HAVE_INSTRUCTIONS: u16 = 0x0100;

// Simple glyph point flags (OpenType `glyf`).
const ON_CURVE: u8 = 0x01;
const X_SHORT: u8 = 0x02;
const Y_SHORT: u8 = 0x04;
const X_SAME_OR_POSITIVE: u8 = 0x10;
const Y_SAME_OR_POSITIVE: u8 = 0x20;

/// The glyphs of `glyf` (block 1's table), `push` and `code` (blocks 2 and 3), as a TTF
/// `glyf` table and the offset of each glyph in it, one more than the glyph count. A glyph's
/// points and instructions are counted in 16 bits, so each is taken from `room` once it is
/// written.
pub(super) fn rebuild(
    glyf: &[u8],
    push: &[u8],
    code: &[u8],
    glyph_count: usize,
    room: &mut usize,
) -> Result<(Vec<u8>, Vec<u32>), MtxError> {
    let mut g = Reader::new(glyf);
    let mut p = Reader::new(push);
    let mut c = Reader::new(code);
    let mut out = Vec::new();
    let mut offsets = Vec::with_capacity(glyph_count + 1);
    for _ in 0..glyph_count {
        let start = out.len();
        offsets.push(u32::try_from(out.len()).map_err(|_| MtxError::Malformed("glyf size"))?);
        let contours = g.i16()?;
        match contours {
            0 => {}
            -1 => composite(&mut g, &mut p, &mut c, &mut out)?,
            n if n > 0 => simple(n, &mut g, &mut p, &mut c, &mut out)?,
            _ => return Err(MtxError::Malformed("glyph contour count")),
        }
        while out.len() % 4 != 0 {
            out.push(0);
        }
        take(room, out.len() - start)?;
    }
    offsets.push(u32::try_from(out.len()).map_err(|_| MtxError::Malformed("glyf size"))?);
    Ok((out, offsets))
}

fn simple(
    mut contours: i16,
    g: &mut Reader<'_>,
    p: &mut Reader<'_>,
    c: &mut Reader<'_>,
    out: &mut Vec<u8>,
) -> Result<(), MtxError> {
    let mut stated_bbox = None;
    if contours == BBOX_STATED {
        contours = g.i16()?;
        stated_bbox = Some([g.i16()?, g.i16()?, g.i16()?, g.i16()?]);
        if contours <= 0 {
            return Err(MtxError::Malformed("glyph contour count"));
        }
    }
    let mut end_points = Vec::with_capacity(contours as usize);
    let mut last: Option<u32> = None;
    for _ in 0..contours {
        let n = u32::from(g.u16_255()?);
        // The first value is the first contour's end point, the rest point counts.
        let end = last.map_or(n, |l| l + n);
        end_points.push(u16::try_from(end).map_err(|_| MtxError::Malformed("glyph points"))?);
        last = Some(end);
    }
    let points = last.map_or(0, |l| l as usize + 1);
    let flags = g.bytes(points)?;
    let (mut x, mut y) = (0i32, 0i32);
    let mut coords = Vec::with_capacity(points);
    for &flag in flags {
        let (dx, dy) = triplet(flag & 0x7F, g)?;
        let moved = |at: i32, by: i32| {
            at.checked_add(by)
                .ok_or(MtxError::Malformed("glyph coordinates"))
        };
        (x, y) = (moved(x, dx)?, moved(y, dy)?);
        coords.push((x, y, flag & 0x80 == 0));
    }
    let instructions = instructions(g, p, c)?;

    let bbox = match stated_bbox {
        Some(b) => b,
        None => {
            let clamp = |v: i32| v.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
            let xs = coords.iter().map(|p| p.0);
            let ys = coords.iter().map(|p| p.1);
            [
                clamp(xs.clone().min().unwrap_or(0)),
                clamp(ys.clone().min().unwrap_or(0)),
                clamp(xs.max().unwrap_or(0)),
                clamp(ys.max().unwrap_or(0)),
            ]
        }
    };
    out.extend_from_slice(&contours.to_be_bytes());
    for v in bbox {
        out.extend_from_slice(&v.to_be_bytes());
    }
    for end in end_points {
        out.extend_from_slice(&end.to_be_bytes());
    }
    write_instructions(&instructions, out)?;
    let (mut xs, mut ys) = (Vec::new(), Vec::new());
    let mut point_flags = Vec::with_capacity(points);
    let (mut px, mut py) = (0i32, 0i32);
    for (x, y, on) in coords {
        let mut flag = if on { ON_CURVE } else { 0 };
        flag |= axis(x - px, X_SHORT, X_SAME_OR_POSITIVE, &mut xs)?;
        flag |= axis(y - py, Y_SHORT, Y_SAME_OR_POSITIVE, &mut ys)?;
        point_flags.push(flag);
        (px, py) = (x, y);
    }
    out.extend_from_slice(&point_flags);
    out.extend_from_slice(&xs);
    out.extend_from_slice(&ys);
    Ok(())
}

/// One coordinate delta in TTF form: nothing for zero, a byte and a sign flag up to 255,
/// a signed word otherwise.
fn axis(delta: i32, short: u8, same_or_positive: u8, out: &mut Vec<u8>) -> Result<u8, MtxError> {
    if delta == 0 {
        return Ok(same_or_positive);
    }
    if delta.unsigned_abs() < 256 {
        out.push(delta.unsigned_abs() as u8);
        return Ok(short | if delta > 0 { same_or_positive } else { 0 });
    }
    let word = i16::try_from(delta).map_err(|_| MtxError::Malformed("glyph coordinate"))?;
    out.extend_from_slice(&word.to_be_bytes());
    Ok(0)
}

/// A point's delta from its flag's low seven bits and the bytes that follow (section
/// 5.11): which bytes carry x and y, what to add and the signs, by the flag's range.
fn triplet(flag: u8, g: &mut Reader<'_>) -> Result<(i32, i32), MtxError> {
    let with_sign = |positive: bool, v: i32| if positive { v } else { -v };
    let f = i32::from(flag);
    Ok(match flag {
        0..=9 => {
            let b = i32::from(g.u8()?);
            (0, with_sign(f & 1 == 1, ((f & 14) << 7) + b))
        }
        10..=19 => {
            let b = i32::from(g.u8()?);
            (with_sign(f & 1 == 1, (((f - 10) & 14) << 7) + b), 0)
        }
        20..=83 => {
            let b0 = f - 20;
            let b1 = i32::from(g.u8()?);
            (
                with_sign(f & 1 == 1, 1 + (b0 & 0x30) + (b1 >> 4)),
                with_sign(f & 2 == 2, 1 + ((b0 & 0x0C) << 2) + (b1 & 0x0F)),
            )
        }
        84..=119 => {
            let b0 = f - 84;
            let (b1, b2) = (i32::from(g.u8()?), i32::from(g.u8()?));
            (
                with_sign(f & 1 == 1, 1 + ((b0 / 12) << 8) + b1),
                with_sign(f & 2 == 2, 1 + (((b0 % 12) >> 2) << 8) + b2),
            )
        }
        120..=123 => {
            let b = g.bytes(3)?;
            let (b1, b2, b3) = (i32::from(b[0]), i32::from(b[1]), i32::from(b[2]));
            (
                with_sign(f & 1 == 1, (b1 << 4) + (b2 >> 4)),
                with_sign(f & 2 == 2, ((b2 & 0x0F) << 8) + b3),
            )
        }
        _ => {
            let b = g.bytes(4)?;
            (
                with_sign(f & 1 == 1, (i32::from(b[0]) << 8) | i32::from(b[1])),
                with_sign(f & 2 == 2, (i32::from(b[2]) << 8) | i32::from(b[3])),
            )
        }
    })
}

fn composite(
    g: &mut Reader<'_>,
    p: &mut Reader<'_>,
    c: &mut Reader<'_>,
    out: &mut Vec<u8>,
) -> Result<(), MtxError> {
    let bbox = g.bytes(8)?;
    let start = g.position();
    let mut flags;
    loop {
        flags = g.u16()?;
        g.u16()?; // the component's glyph
        g.bytes(if flags & ARG_1_AND_2_ARE_WORDS != 0 {
            4
        } else {
            2
        })?;
        let transform = if flags & WE_HAVE_A_SCALE != 0 {
            2
        } else if flags & WE_HAVE_AN_X_AND_Y_SCALE != 0 {
            4
        } else if flags & WE_HAVE_A_TWO_BY_TWO != 0 {
            8
        } else {
            0
        };
        g.bytes(transform)?;
        if flags & MORE_COMPONENTS == 0 {
            break;
        }
    }
    out.extend_from_slice(&(-1i16).to_be_bytes());
    out.extend_from_slice(bbox);
    out.extend_from_slice(g.since(start));
    if flags & WE_HAVE_INSTRUCTIONS != 0 {
        let instructions = instructions(g, p, c)?;
        write_instructions(&instructions, out)?;
    }
    Ok(())
}

/// A glyph's instructions: its push count and code size from block 1, the pushed values
/// from block 2 written as push instructions, then the code from block 3.
fn instructions(
    g: &mut Reader<'_>,
    p: &mut Reader<'_>,
    c: &mut Reader<'_>,
) -> Result<Vec<u8>, MtxError> {
    let push_count = usize::from(g.u16_255()?);
    let code_size = usize::from(g.u16_255()?);
    let values = push_values(p, push_count)?;
    let mut out = push_instructions(&values);
    out.extend_from_slice(c.bytes(code_size)?);
    Ok(out)
}

fn write_instructions(instructions: &[u8], out: &mut Vec<u8>) -> Result<(), MtxError> {
    let len =
        u16::try_from(instructions.len()).map_err(|_| MtxError::Malformed("instruction size"))?;
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(instructions);
    Ok(())
}

/// `count` pushed values, with the hop codes that repeat the value two back (section
/// 6.2.2): Hop3 gives A, X, A and Hop4 A, X, A, Y, A.
fn push_values(p: &mut Reader<'_>, count: usize) -> Result<Vec<i16>, MtxError> {
    const HOP3: u8 = 251;
    const HOP4: u8 = 252;
    let mut values: Vec<i16> = Vec::with_capacity(count);
    while values.len() < count {
        let code = p.peek_u8()?;
        if code == HOP3 || code == HOP4 {
            p.u8()?;
            let a = *values
                .len()
                .checked_sub(2)
                .and_then(|i| values.get(i))
                .ok_or(MtxError::Malformed("hop code at the start"))?;
            values.push(a);
            values.push(p.i16_255()?);
            values.push(a);
            if code == HOP4 {
                values.push(p.i16_255()?);
                values.push(a);
            }
        } else {
            values.push(p.i16_255()?);
        }
    }
    if values.len() != count {
        return Err(MtxError::Malformed("hop code past the push count"));
    }
    Ok(values)
}

/// Push instructions for `values`: runs of bytes as `PUSHB`/`NPUSHB`, the rest as
/// `PUSHW`/`NPUSHW`, at most 255 values each.
fn push_instructions(values: &[i16]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < values.len() {
        let bytes = (0..=255).contains(&values[i]);
        let run = values[i..]
            .iter()
            .take(255)
            .take_while(|v| (0..=255).contains(*v) == bytes)
            .count();
        let chunk = &values[i..i + run];
        match (bytes, run) {
            (true, 1..=8) => out.push(0xB0 + run as u8 - 1),
            (false, 1..=8) => out.push(0xB8 + run as u8 - 1),
            (true, _) => out.extend_from_slice(&[0x40, run as u8]),
            (false, _) => out.extend_from_slice(&[0x41, run as u8]),
        }
        for v in chunk {
            if bytes {
                out.push(*v as u8);
            } else {
                out.extend_from_slice(&v.to_be_bytes());
            }
        }
        i += run;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{push_instructions, push_values, rebuild, simple};
    use crate::mtx::reader::Reader;
    use crate::mtx::{MtxError, TOO_LONG};

    /// 1,000 glyphs of one point and no instructions, seven bytes each.
    #[test]
    fn glyphs_past_the_room_of_their_font_are_refused() {
        let glyphs = [0, 1, 0, 0, 0, 0, 0].repeat(1000);
        let read = |mut room: usize| {
            rebuild(&glyphs, &[], &[], 1000, &mut room).map(|(glyf, _)| (glyf.len(), room))
        };
        let (length, left) = read(1 << 20).expect("the glyphs are read");
        assert!(length > glyphs.len());
        assert_eq!(left, (1 << 20) - length);
        assert_eq!(read(length), Ok((length, 0)));
        assert_eq!(read(length - 1), Err(TOO_LONG));
    }

    /// 40,001 points, each 65,535 units to the right of and above the one before.
    #[test]
    fn a_contour_that_leaves_the_grid_is_refused() {
        let last = 40_000u16;
        let mut glyph = vec![253];
        glyph.extend(last.to_be_bytes());
        glyph.extend(vec![0x7F; usize::from(last) + 1]);
        glyph.extend([0xFF; 4].repeat(usize::from(last) + 1));
        let none = || Reader::new(&[]);
        let mut out = Vec::new();
        assert_eq!(
            simple(
                1,
                &mut Reader::new(&glyph),
                &mut none(),
                &mut none(),
                &mut out
            ),
            Err(MtxError::Malformed("glyph coordinates"))
        );
    }

    /// Section 6.2.2: A, X1, Hop3, X2 is A, X1, A, X2, A, and A, X1, Hop4, X2, X3 is
    /// A, X1, A, X2, A, X3, A.
    #[test]
    fn hop_codes_repeat_the_value_two_back() {
        let mut p = Reader::new(&[7, 1, 251, 2]);
        assert_eq!(push_values(&mut p, 5).unwrap(), [7, 1, 7, 2, 7]);
        let mut p = Reader::new(&[7, 1, 252, 2, 3]);
        assert_eq!(push_values(&mut p, 7).unwrap(), [7, 1, 7, 2, 7, 3, 7]);
        let mut p = Reader::new(&[251, 2]);
        assert!(push_values(&mut p, 3).is_err(), "no value two back");
    }

    #[test]
    fn pushes_are_written_as_byte_and_word_runs() {
        assert_eq!(push_instructions(&[1, 2]), [0xB1, 1, 2]);
        assert_eq!(push_instructions(&[-1]), [0xB8, 0xFF, 0xFF]);
        let nine: Vec<i16> = (0..9).collect();
        let mut expected = vec![0x40, 9];
        expected.extend(0..9u8);
        assert_eq!(push_instructions(&nine), expected);
    }
}

//! LZCOMP decompression (section 3.3 and the sample code's `LZCOMP.C`): literals, one
//! byte copies from two, four or six bytes back, and copy items of a length and a
//! distance, each read through its own adaptive Huffman tree, over a history that
//! starts with a fixed preload; optionally run-length coded on top.

use super::MtxError;
use super::ahuff::Ahuff;
use super::bits::BitReader;

/// The bytes before the data every copy may reach back into.
const PRELOAD_SIZE: usize = 2 * 32 * 96 + 4 * 256;
/// From this distance on, a copy is one byte longer than its length says.
const MAX_2BYTE_DIST: usize = 512;
const LEN_WIDTH: u32 = 3;
const DIST_WIDTH: u32 = 3;

fn preload() -> Vec<u8> {
    let mut out = Vec::with_capacity(PRELOAD_SIZE);
    for k in 0..32u8 {
        for j in 0..96u8 {
            out.push(k);
            out.push(j);
        }
    }
    for j in 0..=255u8 {
        out.extend_from_slice(&[j; 4]);
    }
    out
}

/// The bytes the LZCOMP stream `data` encodes.
pub(super) fn decode(data: &[u8]) -> Result<Vec<u8>, MtxError> {
    let mut bits = BitReader::new(data);
    let run_length = bits.bit()?;
    let mut dist_tree = Ahuff::new(1 << DIST_WIDTH);
    let mut len_tree = Ahuff::new(1 << LEN_WIDTH);
    let out_len = bits.value(24)? as usize;
    // As many three-bit distance symbols as the longest distance in the data needs.
    let mut dist_ranges: usize = 1;
    while (1usize << (DIST_WIDTH as usize * dist_ranges)) < out_len {
        dist_ranges += 1;
    }
    let dup2 = 256 + (1usize << LEN_WIDTH) * dist_ranges;
    let (dup4, dup6) = (dup2 + 1, dup2 + 2);
    let mut sym_tree = Ahuff::new(dup6 + 1);

    let mut history = preload();
    history.reserve(out_len);
    let end = PRELOAD_SIZE + out_len;
    while history.len() < end {
        let symbol = usize::from(sym_tree.read_symbol(&mut bits)?);
        let back = |n: usize, history: &[u8]| history.get(history.len() - n).copied();
        let byte = match symbol {
            s if s < 256 => Some(s as u8),
            s if s == dup2 => back(2, &history),
            s if s == dup4 => back(4, &history),
            s if s == dup6 => back(6, &history),
            _ => None,
        };
        if let Some(byte) = byte {
            history.push(byte);
            continue;
        }
        let (mut length, ranges) = decode_length(symbol, &mut len_tree, &mut bits)?;
        if ranges > dist_ranges {
            return Err(MtxError::Malformed("copy distance ranges"));
        }
        let mut distance = 0usize;
        for _ in 0..ranges {
            distance = (distance << DIST_WIDTH) | usize::from(dist_tree.read_symbol(&mut bits)?);
        }
        distance += 1;
        if distance >= MAX_2BYTE_DIST {
            length += 1;
        }
        // The distance counts back to the tail of the copied string.
        let start = (history.len() + 1)
            .checked_sub(distance + length)
            .ok_or(MtxError::Malformed("copy reaches before the preload"))?;
        if history.len() + length > end {
            return Err(MtxError::Malformed("copy runs past the data"));
        }
        for j in 0..length {
            let byte = history[start + j];
            history.push(byte);
        }
    }
    let out = history.split_off(PRELOAD_SIZE);
    if run_length {
        expand_runs(&out)
    } else {
        Ok(out)
    }
}

/// A copy item's length, read from its first symbol and as many more as it continues
/// through `len_tree`, and the number of distance symbols that follow.
fn decode_length(
    symbol: usize,
    len_tree: &mut Ahuff,
    bits: &mut BitReader<'_>,
) -> Result<(usize, usize), MtxError> {
    let first = symbol - 256;
    let ranges = first / (1 << LEN_WIDTH) + 1;
    let mut chunk = first % (1 << LEN_WIDTH);
    let mut value = 0usize;
    loop {
        let more = chunk & 4 != 0;
        value = (value << 2) | (chunk & 3);
        if !more {
            break;
        }
        if value > (1 << 24) {
            return Err(MtxError::Malformed("copy length"));
        }
        chunk = usize::from(len_tree.read_symbol(bits)?);
    }
    Ok((value + 2, ranges))
}

/// Undoes the run-length coding: the first byte names the escape; an escape followed by
/// zero is the escape byte itself, followed by a count, that many of the byte after it.
fn expand_runs(data: &[u8]) -> Result<Vec<u8>, MtxError> {
    let (&escape, rest) = data
        .split_first()
        .ok_or(MtxError::Malformed("run-length data"))?;
    let mut out = Vec::with_capacity(rest.len());
    let mut bytes = rest.iter().copied();
    while let Some(byte) = bytes.next() {
        if byte != escape {
            out.push(byte);
            continue;
        }
        match bytes.next().ok_or(MtxError::Truncated)? {
            0 => out.push(escape),
            count => {
                let value = bytes.next().ok_or(MtxError::Truncated)?;
                out.extend(std::iter::repeat_n(value, usize::from(count)));
            }
        }
    }
    Ok(out)
}

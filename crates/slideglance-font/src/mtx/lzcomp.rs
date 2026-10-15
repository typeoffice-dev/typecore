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
/// The decoded length field holds 24 bits; a longer length wraps at this.
const LENGTH_WRAP: usize = 1 << 24;
/// A stream whose decoding does not end in the last byte of its block.
const LENGTH_MISMATCH: MtxError =
    MtxError::Malformed("LZCOMP stream does not end where its length does");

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
///
/// The stream stores its decoded length in 24 bits, and an encoder writes a longer one
/// wrapped. The field is tried first, then each length it may have wrapped from up to a
/// generous bound, and the first whose decoding ends with the block is taken: a wrong
/// length sizes the distance symbols wrongly and derails the trees within bytes.
pub(super) fn decode(data: &[u8]) -> Result<Vec<u8>, MtxError> {
    let mut bits = BitReader::new(data);
    let run_length = bits.bit()?;
    let field = bits.value(24)? as usize;
    let first_error = match decode_with_length(data, field) {
        Ok(out) => return finish(out, run_length),
        // Running out of bits before the length is reached is the same disagreement.
        Err(MtxError::Truncated) => LENGTH_MISMATCH,
        Err(e) => e,
    };
    let bound = 32 * data.len();
    let mut out_len = field + LENGTH_WRAP;
    while out_len <= bound {
        if let Ok(out) = decode_with_length(data, out_len) {
            return finish(out, run_length);
        }
        out_len += LENGTH_WRAP;
    }
    Err(first_error)
}

fn finish(out: Vec<u8>, run_length: bool) -> Result<Vec<u8>, MtxError> {
    if run_length {
        expand_runs(&out)
    } else {
        Ok(out)
    }
}

/// The bytes the LZCOMP stream `data` encodes when it decodes to `out_len` bytes,
/// refused unless the stream ends in the block's last byte.
fn decode_with_length(data: &[u8], out_len: usize) -> Result<Vec<u8>, MtxError> {
    let mut bits = BitReader::new(data);
    // The run-length flag and the length field.
    bits.value(25)?;
    let mut dist_tree = Ahuff::new(1 << DIST_WIDTH);
    let mut len_tree = Ahuff::new(1 << LEN_WIDTH);
    // As many three-bit distance symbols as the longest distance in the data needs.
    let mut dist_ranges: usize = 1;
    while (1usize << (DIST_WIDTH as usize * dist_ranges)) < out_len {
        dist_ranges += 1;
    }
    let dup2 = 256 + (1usize << LEN_WIDTH) * dist_ranges;
    let (dup4, dup6) = (dup2 + 1, dup2 + 2);
    let mut sym_tree = Ahuff::new(dup6 + 1);

    let mut history = preload();
    // A wrong candidate length is refused long before it is reached.
    history.reserve(out_len.min(8 * data.len()));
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
    if !bits.at_last_byte() {
        return Err(LENGTH_MISMATCH);
    }
    Ok(history.split_off(PRELOAD_SIZE))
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

#[cfg(test)]
mod tests {
    use super::{LENGTH_MISMATCH, decode};

    /// Block 1 of the committed sample's MicroType Express payload.
    fn sample_block() -> Vec<u8> {
        let eot: &[u8] =
            include_bytes!("../../../../testing/fixtures/fonts/SlideglanceTest-MtxSample.eot");
        let le32 = |at: usize| u32::from_le_bytes([eot[at], eot[at + 1], eot[at + 2], eot[at + 3]]);
        let (size, data) = (le32(0) as usize, le32(4) as usize);
        let payload = &eot[size - data..size];
        let offset2 = (usize::from(payload[4]) << 16)
            | (usize::from(payload[5]) << 8)
            | usize::from(payload[6]);
        payload[10..offset2].to_vec()
    }

    /// The length field: the 24 bits after the run-length flag.
    fn length_field(block: &[u8]) -> u32 {
        u32::from_be_bytes([block[0], block[1], block[2], block[3]]) >> 7 & 0xFF_FFFF
    }

    fn set_length_field(block: &mut [u8], value: u32) {
        let word = u32::from_be_bytes([block[0], block[1], block[2], block[3]]);
        let word = (word & !(0xFF_FFFF << 7)) | (value << 7);
        block[..4].copy_from_slice(&word.to_be_bytes());
    }

    #[test]
    fn the_stored_length_decodes_to_the_end_of_the_block() {
        let block = sample_block();
        let out = decode(&block).unwrap();
        assert_eq!(out.len(), length_field(&block) as usize);
    }

    #[test]
    fn a_length_the_stream_does_not_end_at_is_refused() {
        let mut block = sample_block();
        let field = length_field(&block);
        set_length_field(&mut block, field + 1);
        assert_eq!(decode(&block), Err(LENGTH_MISMATCH));
    }

    #[test]
    fn a_stream_that_ends_before_its_block_is_refused() {
        let mut block = sample_block();
        block.push(0);
        assert_eq!(decode(&block), Err(LENGTH_MISMATCH));
    }
}

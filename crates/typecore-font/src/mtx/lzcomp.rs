//! LZCOMP decompression (section 3.3 and the sample code's `LZCOMP.C`): literals, one
//! byte copies from two, four or six bytes back, and copy items of a length and a
//! distance, each read through its own adaptive Huffman tree, over a history that
//! starts with a fixed preload; optionally run-length coded on top.

use super::ahuff::Ahuff;
use super::bits::BitReader;
use super::{MtxError, TOO_LONG};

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

/// The bytes the LZCOMP stream `data` encodes, `most` of them at the most. `made` grows by every
/// byte decoded on the way, those of a length that was tried and did not hold among them.
///
/// The stream stores its decoded length in 24 bits, and an encoder writes a longer one
/// wrapped. The field is tried first, then each length it may have wrapped from up to a
/// generous bound, and the first whose decoding ends with the block is taken: a wrong
/// length sizes the distance symbols wrongly and derails the trees within bytes.
pub(super) fn decode(data: &[u8], most: usize, made: &mut u64) -> Result<Vec<u8>, MtxError> {
    let mut bits = BitReader::new(data);
    let run_length = bits.bit()?;
    let field = bits.value(24)? as usize;
    if field > most {
        return Err(TOO_LONG);
    }
    let first_error = match decode_with_length(data, field, field, made) {
        Ok(out) => return finish(out, run_length, most, made),
        // Running out of bits before the length is reached is the same disagreement.
        Err(MtxError::Truncated) => LENGTH_MISMATCH,
        Err(e) => e,
    };
    let bound = data.len().saturating_mul(32).min(most);
    let mut out_len = field + LENGTH_WRAP;
    while out_len <= bound {
        // The lengths that size the distance symbols alike read the stream alike, so one
        // decoding answers for all of them.
        let mut last = out_len;
        while last + LENGTH_WRAP <= bound && dist_ranges(last + LENGTH_WRAP) == dist_ranges(last) {
            last += LENGTH_WRAP;
        }
        if let Ok(out) = decode_with_length(data, out_len, last, made) {
            return finish(out, run_length, most, made);
        }
        out_len = last + LENGTH_WRAP;
    }
    Err(first_error)
}

fn finish(
    out: Vec<u8>,
    run_length: bool,
    most: usize,
    made: &mut u64,
) -> Result<Vec<u8>, MtxError> {
    if !run_length {
        return Ok(out);
    }
    let mut expanded = Vec::with_capacity(out.len());
    let whole = expand_runs(&out, most, &mut expanded);
    *made += expanded.len() as u64;
    whole.map(|()| expanded)
}

/// As many three-bit distance symbols as the longest distance in `out_len` bytes needs.
fn dist_ranges(out_len: usize) -> usize {
    let mut ranges = 1;
    while (1usize << (DIST_WIDTH as usize * ranges)) < out_len {
        ranges += 1;
    }
    ranges
}

/// The bytes the LZCOMP stream `data` encodes when it decodes to `first` bytes, or to as many
/// more as the length field wraps at, once or more, up to `last`: the first of these the
/// stream ends in the block's last byte at. `first` and `last` size the distance symbols
/// alike. `made` grows by the bytes decoded, whether the stream ends there or not.
fn decode_with_length(
    data: &[u8],
    first: usize,
    last: usize,
    made: &mut u64,
) -> Result<Vec<u8>, MtxError> {
    let mut history = preload();
    // A wrong candidate length is refused long before it is reached.
    history.reserve(first.min(data.len().saturating_mul(8)));
    let whole = extend(&mut history, data, first, last);
    *made += (history.len() - PRELOAD_SIZE) as u64;
    whole.map(|()| history.split_off(PRELOAD_SIZE))
}

/// The preload in `history` extended by the bytes [`decode_with_length`] looks for.
fn extend(history: &mut Vec<u8>, data: &[u8], first: usize, last: usize) -> Result<(), MtxError> {
    let mut bits = BitReader::new(data);
    // The run-length flag and the length field.
    bits.value(25)?;
    let mut dist_tree = Ahuff::new(1 << DIST_WIDTH);
    let mut len_tree = Ahuff::new(1 << LEN_WIDTH);
    let dist_ranges = dist_ranges(first);
    let dup2 = 256 + (1usize << LEN_WIDTH) * dist_ranges;
    let (dup4, dup6) = (dup2 + 1, dup2 + 2);
    let mut sym_tree = Ahuff::new(dup6 + 1);

    let mut end = PRELOAD_SIZE + first;
    let last = PRELOAD_SIZE + last;
    loop {
        if history.len() == end {
            if bits.at_last_byte() {
                return Ok(());
            }
            if end == last {
                return Err(LENGTH_MISMATCH);
            }
            end += LENGTH_WRAP;
        }
        let symbol = usize::from(sym_tree.read_symbol(&mut bits)?);
        let back = |n: usize, history: &[u8]| history.get(history.len() - n).copied();
        let byte = match symbol {
            s if s < 256 => Some(s as u8),
            s if s == dup2 => back(2, history),
            s if s == dup4 => back(4, history),
            s if s == dup6 => back(6, history),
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
        while history.len() + length > end {
            if end == last {
                return Err(MtxError::Malformed("copy runs past the data"));
            }
            end += LENGTH_WRAP;
        }
        for j in 0..length {
            let byte = history[start + j];
            history.push(byte);
        }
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

/// Undoes the run-length coding of `data` into `out`: the first byte names the escape; an escape
/// followed by zero is the escape byte itself, followed by a count, that many of the byte after
/// it. More than `most` bytes are refused.
fn expand_runs(data: &[u8], most: usize, out: &mut Vec<u8>) -> Result<(), MtxError> {
    let (&escape, rest) = data
        .split_first()
        .ok_or(MtxError::Malformed("run-length data"))?;
    let mut bytes = rest.iter().copied();
    while let Some(byte) = bytes.next() {
        if out.len() > most {
            return Err(TOO_LONG);
        }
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
    if out.len() > most {
        return Err(TOO_LONG);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::{FONT_BYTES, MtxError};
    use super::{LENGTH_MISMATCH, LENGTH_WRAP, PRELOAD_SIZE, TOO_LONG, preload};

    fn decode(block: &[u8], most: usize) -> Result<Vec<u8>, MtxError> {
        super::decode(block, most, &mut 0)
    }

    fn decode_with_length(block: &[u8], first: usize, last: usize) -> Result<Vec<u8>, MtxError> {
        super::decode_with_length(block, first, last, &mut 0)
    }

    fn expand_runs(data: &[u8], most: usize) -> Result<Vec<u8>, MtxError> {
        let mut out = Vec::new();
        super::expand_runs(data, most, &mut out).map(|()| out)
    }

    /// What the 24-bit length field holds at most, plus one: a longer decoded length is
    /// stored wrapped at this. Written here rather than read from the decoder so a change
    /// to the decoder's constant is not followed by the blocks the tests build.
    const FIELD_WRAP: usize = 1 << 24;

    /// Block 1 of the committed sample's MicroType Express payload.
    fn sample_block() -> Vec<u8> {
        let eot: &[u8] =
            include_bytes!("../../../../testing/fixtures/fonts/TypecoreTest-MtxSample.eot");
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
        let out = decode(&block, FONT_BYTES).unwrap();
        assert_eq!(out.len(), length_field(&block) as usize);
    }

    #[test]
    fn a_length_the_stream_does_not_end_at_is_refused() {
        let mut block = sample_block();
        let field = length_field(&block);
        set_length_field(&mut block, field + 1);
        assert_eq!(decode(&block, FONT_BYTES), Err(LENGTH_MISMATCH));
    }

    #[test]
    fn a_stream_that_ends_before_its_block_is_refused() {
        let mut block = sample_block();
        block.push(0);
        assert_eq!(decode(&block, FONT_BYTES), Err(LENGTH_MISMATCH));
    }

    #[test]
    fn the_bytes_of_a_block_that_is_refused_are_counted() {
        let mut block = sample_block();
        let length = u64::from(length_field(&block));
        let mut made = 0;
        super::decode(&block, FONT_BYTES, &mut made).unwrap();
        assert_eq!(made, length);
        // It decodes to its length and does not end there.
        block.push(0);
        assert!(super::decode(&block, FONT_BYTES, &mut made).is_err());
        assert_eq!(made, 2 * length);
    }

    /// The adaptive Huffman tree of the sample code (`AHUFF`), written again for encoding:
    /// the decoder's own is private to its module and only reads. Both grow the same tree
    /// from the same symbols, so a symbol is written as the path from the root to its leaf.
    mod encoder {
        const ROOT: usize = 1;

        #[derive(Clone, Copy, Default)]
        struct Node {
            up: usize,
            left: usize,
            right: usize,
            code: Option<u16>,
            weight: u64,
        }

        pub struct Tree {
            nodes: Vec<Node>,
            leaf_of: Vec<usize>,
        }

        /// Bits written from the most significant down, the order `BitReader` reads them in.
        #[derive(Default)]
        pub struct BitWriter {
            pub bytes: Vec<u8>,
            used: u8,
        }

        impl BitWriter {
            pub fn bit(&mut self, bit: bool) {
                if self.used == 0 {
                    self.bytes.push(0);
                }
                if bit && let Some(last) = self.bytes.last_mut() {
                    *last |= 0x80 >> self.used;
                }
                self.used = (self.used + 1) % 8;
            }

            pub fn value(&mut self, bits: u32, value: u32) {
                for shift in (0..bits).rev() {
                    self.bit(value >> shift & 1 == 1);
                }
            }
        }

        impl Tree {
            pub fn new(range: usize) -> Self {
                let mut nodes = vec![Node::default(); 2 * range];
                for (i, node) in nodes.iter_mut().enumerate().skip(2) {
                    node.up = i / 2;
                    node.weight = 1;
                }
                for (i, node) in nodes.iter_mut().enumerate().take(range).skip(ROOT) {
                    node.left = 2 * i;
                    node.right = 2 * i + 1;
                }
                let mut leaf_of = vec![0; range];
                for i in 0..range {
                    nodes[range + i].code = u16::try_from(i).ok();
                    leaf_of[i] = range + i;
                }
                for i in (ROOT..range).rev() {
                    nodes[i].weight = nodes[2 * i].weight + nodes[2 * i + 1].weight;
                }
                let mut tree = Self { nodes, leaf_of };
                if range > 256 && range < 512 {
                    tree.update_weight(tree.leaf_of[256]);
                    tree.update_weight(tree.leaf_of[257]);
                    for _ in 0..12 {
                        tree.update_weight(tree.leaf_of[range - 3]);
                    }
                    for _ in 0..6 {
                        tree.update_weight(tree.leaf_of[range - 2]);
                    }
                } else {
                    for _ in 0..2 {
                        for i in 0..range {
                            tree.update_weight(tree.leaf_of[i]);
                        }
                    }
                }
                tree
            }

            /// Writes `symbol` and counts it, as the decoder does on reading it.
            pub fn write(&mut self, symbol: usize, out: &mut BitWriter) {
                let leaf = self.leaf_of[symbol];
                let mut path = Vec::new();
                let mut at = leaf;
                while at != ROOT {
                    let up = self.nodes[at].up;
                    path.push(self.nodes[up].right == at);
                    at = up;
                }
                for bit in path.into_iter().rev() {
                    out.bit(bit);
                }
                self.update_weight(leaf);
            }

            fn update_weight(&mut self, mut a: usize) {
                while a != ROOT {
                    let weight = self.nodes[a].weight;
                    let mut b = a - 1;
                    if self.nodes[b].weight == weight {
                        while b > ROOT && self.nodes[b - 1].weight == weight {
                            b -= 1;
                        }
                        if b > ROOT {
                            self.swap_nodes(a, b);
                            a = b;
                        }
                    }
                    self.nodes[a].weight = weight + 1;
                    a = self.nodes[a].up;
                }
                self.nodes[ROOT].weight += 1;
            }

            fn swap_nodes(&mut self, a: usize, b: usize) {
                let (up_a, up_b) = (self.nodes[a].up, self.nodes[b].up);
                self.nodes.swap(a, b);
                self.nodes[a].up = up_a;
                self.nodes[b].up = up_b;
                for node in [a, b] {
                    match self.nodes[node].code {
                        None => {
                            let (left, right) = (self.nodes[node].left, self.nodes[node].right);
                            self.nodes[left].up = node;
                            self.nodes[right].up = node;
                        }
                        Some(code) => self.leaf_of[usize::from(code)] = node,
                    }
                }
            }
        }
    }

    /// An LZCOMP block whose decoded length is `field + wraps * 2^24` while its length
    /// field holds `field` alone, and the bytes it decodes to: `literals` literals, then
    /// copies of the literals so far (distance 1; never the preload, which holds every
    /// byte value) that double them until the length is reached. With `run_length`, the
    /// block is run-length coded over those bytes, the first of which is an escape byte
    /// that none of the others equals.
    fn wrapped_block(
        field: u32,
        wraps: usize,
        literals: usize,
        run_length: bool,
    ) -> (Vec<u8>, Vec<u8>) {
        use encoder::{BitWriter, Tree};

        let total = field as usize + wraps * FIELD_WRAP;
        let mut dist_ranges = 1;
        while (1usize << (3 * dist_ranges)) < total {
            dist_ranges += 1;
        }
        let mut symbols = Tree::new(256 + 8 * dist_ranges + 3);
        let mut lengths = Tree::new(8);
        let mut distances = Tree::new(8);
        let mut out = BitWriter::default();
        out.bit(run_length);
        out.value(24, field);

        fn literal(symbols: &mut Tree, byte: u8, history: &mut Vec<u8>, out: &mut BitWriter) {
            symbols.write(usize::from(byte), out);
            history.push(byte);
        }

        let mut history = preload();
        for i in 0..literals {
            // Bytes from 0 to 250 only, so 255 is free to be the escape byte.
            let byte = if run_length && i == 0 {
                255
            } else {
                (i % 251) as u8
            };
            literal(&mut symbols, byte, &mut history, &mut out);
        }
        // Copies start after the preload and the escape byte.
        let source = PRELOAD_SIZE + usize::from(run_length);
        let end = PRELOAD_SIZE + total;
        while history.len() < end {
            let room = end - history.len();
            if room < 2 {
                literal(&mut symbols, 0, &mut history, &mut out);
                continue;
            }
            // A copy of `length` bytes is stored as `length - 2`, in base 4 digits of two
            // bits, the first inside the symbol and each continued by a flag bit.
            let length = (history.len() - source).min(room);
            let mut digits = Vec::new();
            let mut rest = length - 2;
            loop {
                digits.push(rest % 4);
                rest /= 4;
                if rest == 0 {
                    break;
                }
            }
            digits.reverse();
            let chunk = |i: usize| digits[i] | if i + 1 < digits.len() { 4 } else { 0 };
            symbols.write(256 + chunk(0), &mut out);
            for i in 1..digits.len() {
                lengths.write(chunk(i), &mut out);
            }
            // One distance digit of zero: the copy ends at the last byte written.
            distances.write(0, &mut out);
            let start = history.len() - length;
            history.extend_from_within(start..);
        }
        (
            out.bytes,
            history.split_off(PRELOAD_SIZE + usize::from(run_length)),
        )
    }

    /// Decodes a block whose length field holds `1000` and whose decoded length is that
    /// plus `wraps` times 2^24: only the recovery of the wrapped length can read it. The
    /// recovery tries lengths up to 32 bytes decoded per byte of block, so the block holds
    /// enough literals (about 8 bits each) to admit the length.
    fn assert_recovered(wraps: usize, literals: usize, run_length: bool) {
        let field = 1000;
        let (block, expected) = wrapped_block(field, wraps, literals, run_length);
        assert_eq!(length_field(&block), field);
        let decoded_length = field as usize + wraps * FIELD_WRAP;
        assert!(
            block.len() * 32 >= decoded_length,
            "{} bytes of block cannot reach {decoded_length} decoded bytes",
            block.len(),
        );
        assert!(
            decode_with_length(&block, field as usize, field as usize).is_err(),
            "the stored length alone is not the block's length"
        );
        let out = decode(&block, FONT_BYTES).expect("the wrapped length is found");
        assert!(
            out == expected,
            "{} bytes decoded, {} expected",
            out.len(),
            expected.len()
        );
    }

    #[test]
    fn a_length_wrapped_once_is_recovered() {
        assert_recovered(1, 600_000, false);
    }

    #[test]
    fn a_wrapped_length_is_recovered_in_a_run_length_coded_block() {
        assert_recovered(1, 600_000, true);
    }

    #[test]
    fn a_length_wrapped_twice_is_recovered() {
        assert_recovered(2, 1_200_000, false);
    }

    /// The lengths past the first wrap size the distance symbols alike, so one decoding is
    /// asked at each of them: it ends at the second where the block does.
    #[test]
    fn one_decoding_answers_for_every_length_a_field_may_have_wrapped_from() {
        let field = 1000;
        for wraps in [1, 2] {
            let (block, expected) = wrapped_block(field, wraps, 1000, false);
            let first = field as usize + LENGTH_WRAP;
            let out = decode_with_length(&block, first, first + 2 * LENGTH_WRAP);
            assert!(out == Ok(expected), "wrapped {wraps} times");
        }
    }

    /// The few hundred bytes of the block state 16 MiB; the font they stand in has room for
    /// less.
    #[test]
    fn a_block_longer_than_its_font_may_be_is_refused() {
        let (block, expected) = wrapped_block(1000, 1, 600_000, false);
        assert!(decode(&block, expected.len() - 1).is_err());
        let (block, expected) = wrapped_block(100_000, 0, 10, false);
        assert!(block.len() < 1000);
        assert_eq!(decode(&block, expected.len() - 1), Err(TOO_LONG));
        assert_eq!(decode(&block, expected.len()), Ok(expected));
    }

    #[test]
    fn runs_longer_than_the_font_may_be_are_refused() {
        // The escape byte, then runs of 200 zeros in three bytes each.
        let mut data = vec![255];
        data.extend([255, 200, 0].repeat(1000));
        assert_eq!(expand_runs(&data, 200_000), Ok(vec![0; 200_000]));
        assert_eq!(expand_runs(&data, 199_999), Err(TOO_LONG));
    }
}

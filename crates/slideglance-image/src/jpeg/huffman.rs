//! Entropy-coded data read byte by byte (stuffed zeros removed, a marker ending the data),
//! Huffman tables, and the Huffman decoding of DCT scans, sequential and progressive, and of
//! lossless differences (T.81, F.2.2, G.2 and H.2; libjpeg's `jdhuff.c`, `jdphuff.c` and
//! `jdlhuff.c`).

use super::markers::ZIGZAG;

/// Entropy-coded data from a scan's start.
pub(super) struct Source<'d> {
    data: &'d [u8],
    pub(super) pos: usize,
    /// The marker that ended the data, once one was met; zeros are read after it.
    pub(super) marker: Option<u8>,
    /// Whether a zero was read past the data since the last restart: the data ended before
    /// what was decoded from it.
    padded: bool,
    bits: u32,
    count: u32,
}

impl<'d> Source<'d> {
    pub(super) fn new(data: &'d [u8], pos: usize) -> Self {
        Self {
            data,
            pos,
            marker: None,
            padded: false,
            bits: 0,
            count: 0,
        }
    }

    /// Whether the data ended before what was read from it since the last restart: the
    /// zeros that stood for the missing bytes were read.
    pub(super) fn padded(&self) -> bool {
        self.padded
    }

    /// The next data byte, a stuffed `FF 00` read as `FF`; zero once a marker is met.
    pub(super) fn byte(&mut self) -> u8 {
        if self.marker.is_some() {
            self.padded = true;
            return 0;
        }
        let Some(&b) = self.data.get(self.pos) else {
            self.marker = Some(0xD9);
            self.padded = true;
            return 0;
        };
        if b != 0xFF {
            self.pos += 1;
            return b;
        }
        // Fill bytes before a marker are passed over.
        let mut next = self.pos + 1;
        while self.data.get(next) == Some(&0xFF) {
            next += 1;
        }
        match self.data.get(next) {
            Some(0) => {
                self.pos = next + 1;
                0xFF
            }
            Some(&m) => {
                self.marker = Some(m);
                self.pos = next - 1;
                self.padded = true;
                0
            }
            None => {
                self.marker = Some(0xD9);
                self.padded = true;
                0
            }
        }
    }

    /// The next `n` bits (up to 16), first bit highest.
    pub(super) fn bits(&mut self, n: u32) -> u32 {
        while self.count < n {
            self.bits = (self.bits << 8) | u32::from(self.byte());
            self.count += 8;
        }
        self.count -= n;
        (self.bits >> self.count) & ((1 << n) - 1)
    }

    pub(super) fn bit(&mut self) -> bool {
        self.bits(1) == 1
    }

    /// A value of `s` bits as T.81 F.2.2.1 extends it: below half its range it is negative.
    pub(super) fn extend(&mut self, s: u32) -> i32 {
        if s == 0 {
            return 0;
        }
        // At most 16 bits, so the value fits.
        let v = self.bits(s) as i32;
        if v < 1 << (s - 1) {
            v - (1 << s) + 1
        } else {
            v
        }
    }

    /// Passes a restart marker: the bits left are dropped and the data resumes after the
    /// next `RSTn`, wherever it stands.
    pub(super) fn restart(&mut self) {
        self.bits = 0;
        self.count = 0;
        if self.marker.is_none() {
            self.skip_to_marker();
        }
        if matches!(self.marker, Some(0xD0..=0xD7)) {
            // `pos` stands on the marker's `FF`: step past both bytes.
            self.pos += 2;
            self.marker = None;
            self.padded = false;
        }
    }

    /// Where the next marker segment starts, once the scan is decoded.
    pub(super) fn end(&mut self) -> usize {
        if self.marker.is_none() {
            self.skip_to_marker();
        }
        while matches!(self.marker, Some(0xD0..=0xD7)) {
            self.pos += 2;
            self.marker = None;
            self.skip_to_marker();
        }
        self.pos
    }

    fn skip_to_marker(&mut self) {
        let padded = self.padded;
        while self.marker.is_none() {
            self.byte();
        }
        self.padded = padded;
    }
}

/// A Huffman table, decoded code length by code length (T.81, F.2.2.3).
#[derive(Clone, Debug)]
pub(super) struct Table {
    /// The largest code of each length, or -1 for none.
    max_code: [i32; 17],
    /// The index in `values` of each length's first code, less that code.
    offset: [i32; 17],
    values: Vec<u8>,
}

impl Table {
    pub(super) fn new(counts: &[u8; 16], values: &[u8]) -> Result<Self, String> {
        let mut max_code = [-1i32; 17];
        let mut offset = [0i32; 17];
        let mut code = 0i32;
        let mut k = 0i32;
        for len in 1..=16 {
            let n = i32::from(counts[len - 1]);
            if n > 0 {
                offset[len] = k - code;
                code += n;
                k += n;
                max_code[len] = code - 1;
                if code > 1 << len {
                    return Err(String::from("a Huffman table with too many codes"));
                }
            }
            code <<= 1;
        }
        Ok(Self {
            max_code,
            offset,
            values: values.to_vec(),
        })
    }

    pub(super) fn decode(&self, src: &mut Source<'_>) -> Result<u8, String> {
        let mut code = 0i32;
        for len in 1..=16 {
            code = (code << 1) | i32::from(src.bit());
            if code <= self.max_code[len] {
                // Within the table by construction.
                let index = (code + self.offset[len]) as usize;
                return self
                    .values
                    .get(index)
                    .copied()
                    .ok_or_else(|| String::from("a Huffman code past its table"));
            }
        }
        Err(String::from("an invalid Huffman code"))
    }
}

/// The Huffman decoder's state across a scan's blocks.
#[derive(Default)]
pub(super) struct HuffmanState {
    pub(super) dc_pred: [i32; 4],
    pub(super) eob_run: u32,
}

/// One block of a sequential scan into `block` (natural order).
pub(super) fn sequential(
    src: &mut Source<'_>,
    dc: &Table,
    ac: &Table,
    pred: &mut i32,
    block: &mut [i32; 64],
) -> Result<(), String> {
    let s = u32::from(dc.decode(src)?);
    *pred = pred.wrapping_add(src.extend(s));
    block[0] = *pred;
    let mut k = 1;
    while k < 64 {
        let rs = ac.decode(src)?;
        let (r, s) = (usize::from(rs >> 4), u32::from(rs & 15));
        if s == 0 {
            if r != 15 {
                break;
            }
            k += 16;
            continue;
        }
        k += r;
        if k > 63 {
            return Err(String::from("a coefficient past the block"));
        }
        block[ZIGZAG[k]] = src.extend(s);
        k += 1;
    }
    Ok(())
}

/// One block's DC coefficient of a progressive scan's first pass.
pub(super) fn dc_first(
    src: &mut Source<'_>,
    dc: &Table,
    pred: &mut i32,
    al: u8,
    block: &mut [i32; 64],
) -> Result<(), String> {
    let s = u32::from(dc.decode(src)?);
    *pred = pred.wrapping_add(src.extend(s));
    block[0] = pred.wrapping_shl(u32::from(al));
    Ok(())
}

/// One block's DC refinement bit.
pub(super) fn dc_refine(src: &mut Source<'_>, al: u8, block: &mut [i32; 64]) {
    if src.bit() {
        block[0] |= 1 << al;
    }
}

/// One block's AC coefficients `ss` to `se` of a progressive scan's first pass.
pub(super) fn ac_first(
    src: &mut Source<'_>,
    ac: &Table,
    state: &mut HuffmanState,
    (ss, se, al): (usize, usize, u8),
    block: &mut [i32; 64],
) -> Result<(), String> {
    if state.eob_run > 0 {
        state.eob_run -= 1;
        return Ok(());
    }
    let mut k = ss;
    while k <= se {
        let rs = ac.decode(src)?;
        let (r, s) = (usize::from(rs >> 4), u32::from(rs & 15));
        if s == 0 {
            if r < 15 {
                state.eob_run = (1 << r) - 1;
                if r > 0 {
                    state.eob_run += src.bits(r as u32);
                }
                break;
            }
            k += 16;
            continue;
        }
        k += r;
        if k > 63 {
            return Err(String::from("a coefficient past the block"));
        }
        block[ZIGZAG[k]] = src.extend(s).wrapping_shl(u32::from(al));
        k += 1;
    }
    Ok(())
}

/// One block's AC refinement of a progressive scan (libjpeg's `decode_mcu_AC_refine`).
pub(super) fn ac_refine(
    src: &mut Source<'_>,
    ac: &Table,
    state: &mut HuffmanState,
    (ss, se, al): (usize, usize, u8),
    block: &mut [i32; 64],
) -> Result<(), String> {
    let p1 = 1i32 << al;
    let m1 = -1i32 << al;
    let refine = |src: &mut Source<'_>, coef: &mut i32| {
        if src.bit() && (*coef & p1) == 0 {
            *coef += if *coef >= 0 { p1 } else { m1 };
        }
    };
    let mut k = ss;
    if state.eob_run == 0 {
        while k <= se {
            let rs = ac.decode(src)?;
            let mut r = i32::from(rs >> 4);
            let s = rs & 15;
            let mut value = 0;
            if s != 0 {
                value = if src.bit() { p1 } else { m1 };
            } else if r != 15 {
                state.eob_run = 1 << r;
                if r > 0 {
                    state.eob_run += src.bits(r as u32);
                }
                break;
            }
            while k <= se {
                let coef = &mut block[ZIGZAG[k]];
                if *coef != 0 {
                    refine(src, coef);
                } else {
                    if r == 0 {
                        break;
                    }
                    r -= 1;
                }
                k += 1;
            }
            if value != 0 && k <= se {
                block[ZIGZAG[k]] = value;
            }
            k += 1;
        }
    }
    if state.eob_run > 0 {
        while k <= se {
            let coef = &mut block[ZIGZAG[k]];
            if *coef != 0 {
                refine(src, coef);
            }
            k += 1;
        }
        state.eob_run -= 1;
    }
    Ok(())
}

/// One lossless difference (T.81, H.1.2.2): category 16 stands for 32768 with no bits.
pub(super) fn difference(src: &mut Source<'_>, table: &Table) -> Result<i32, String> {
    let s = table.decode(src)?;
    Ok(match s {
        16 => 32768,
        0..=15 => src.extend(u32::from(s)),
        _ => return Err(String::from("a lossless difference category past 16")),
    })
}

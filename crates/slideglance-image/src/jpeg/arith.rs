//! Arithmetic decoding of DCT scans, sequential and progressive (T.81, Annexes D and F.2.4;
//! ported from libjpeg's `jdarith.c` and `jaricom.c`).

use super::huffman::Source;
use super::markers::ZIGZAG;

/// T.81 Table D.2, one entry a state: `Qe << 16 | Next_Index_MPS << 8 | Switch_MPS << 7 |
/// Next_Index_LPS`; the last entry is the fixed probability of a half (T.851, Table 5).
const QE: [u32; 114] = {
    const fn v(qe: u32, lps: u32, mps: u32, switch: u32) -> u32 {
        (qe << 16) | (mps << 8) | (switch << 7) | lps
    }
    [
        v(0x5a1d, 1, 1, 1),
        v(0x2586, 14, 2, 0),
        v(0x1114, 16, 3, 0),
        v(0x080b, 18, 4, 0),
        v(0x03d8, 20, 5, 0),
        v(0x01da, 23, 6, 0),
        v(0x00e5, 25, 7, 0),
        v(0x006f, 28, 8, 0),
        v(0x0036, 30, 9, 0),
        v(0x001a, 33, 10, 0),
        v(0x000d, 35, 11, 0),
        v(0x0006, 9, 12, 0),
        v(0x0003, 10, 13, 0),
        v(0x0001, 12, 13, 0),
        v(0x5a7f, 15, 15, 1),
        v(0x3f25, 36, 16, 0),
        v(0x2cf2, 38, 17, 0),
        v(0x207c, 39, 18, 0),
        v(0x17b9, 40, 19, 0),
        v(0x1182, 42, 20, 0),
        v(0x0cef, 43, 21, 0),
        v(0x09a1, 45, 22, 0),
        v(0x072f, 46, 23, 0),
        v(0x055c, 48, 24, 0),
        v(0x0406, 49, 25, 0),
        v(0x0303, 51, 26, 0),
        v(0x0240, 52, 27, 0),
        v(0x01b1, 54, 28, 0),
        v(0x0144, 56, 29, 0),
        v(0x00f5, 57, 30, 0),
        v(0x00b7, 59, 31, 0),
        v(0x008a, 60, 32, 0),
        v(0x0068, 62, 33, 0),
        v(0x004e, 63, 34, 0),
        v(0x003b, 32, 35, 0),
        v(0x002c, 33, 9, 0),
        v(0x5ae1, 37, 37, 1),
        v(0x484c, 64, 38, 0),
        v(0x3a0d, 65, 39, 0),
        v(0x2ef1, 67, 40, 0),
        v(0x261f, 68, 41, 0),
        v(0x1f33, 69, 42, 0),
        v(0x19a8, 70, 43, 0),
        v(0x1518, 72, 44, 0),
        v(0x1177, 73, 45, 0),
        v(0x0e74, 74, 46, 0),
        v(0x0bfb, 75, 47, 0),
        v(0x09f8, 77, 48, 0),
        v(0x0861, 78, 49, 0),
        v(0x0706, 79, 50, 0),
        v(0x05cd, 48, 51, 0),
        v(0x04de, 50, 52, 0),
        v(0x040f, 50, 53, 0),
        v(0x0363, 51, 54, 0),
        v(0x02d4, 52, 55, 0),
        v(0x025c, 53, 56, 0),
        v(0x01f8, 54, 57, 0),
        v(0x01a4, 55, 58, 0),
        v(0x0160, 56, 59, 0),
        v(0x0125, 57, 60, 0),
        v(0x00f6, 58, 61, 0),
        v(0x00cb, 59, 62, 0),
        v(0x00ab, 61, 63, 0),
        v(0x008f, 61, 32, 0),
        v(0x5b12, 65, 65, 1),
        v(0x4d04, 80, 66, 0),
        v(0x412c, 81, 67, 0),
        v(0x37d8, 82, 68, 0),
        v(0x2fe8, 83, 69, 0),
        v(0x293c, 84, 70, 0),
        v(0x2379, 86, 71, 0),
        v(0x1edf, 87, 72, 0),
        v(0x1aa9, 87, 73, 0),
        v(0x174e, 72, 74, 0),
        v(0x1424, 72, 75, 0),
        v(0x119c, 74, 76, 0),
        v(0x0f6b, 74, 77, 0),
        v(0x0d51, 75, 78, 0),
        v(0x0bb6, 77, 79, 0),
        v(0x0a40, 77, 48, 0),
        v(0x5832, 80, 81, 1),
        v(0x4d1c, 88, 82, 0),
        v(0x438e, 89, 83, 0),
        v(0x3bdd, 90, 84, 0),
        v(0x34ee, 91, 85, 0),
        v(0x2eae, 92, 86, 0),
        v(0x299a, 93, 87, 0),
        v(0x2516, 86, 71, 0),
        v(0x5570, 88, 89, 1),
        v(0x4ca9, 95, 90, 0),
        v(0x44d9, 96, 91, 0),
        v(0x3e22, 97, 92, 0),
        v(0x3824, 99, 93, 0),
        v(0x32b4, 99, 94, 0),
        v(0x2e17, 93, 86, 0),
        v(0x56a8, 95, 96, 1),
        v(0x4f46, 101, 97, 0),
        v(0x47e5, 102, 98, 0),
        v(0x41cf, 103, 99, 0),
        v(0x3c3d, 104, 100, 0),
        v(0x375e, 99, 93, 0),
        v(0x5231, 105, 102, 0),
        v(0x4c0f, 106, 103, 0),
        v(0x4639, 107, 104, 0),
        v(0x415e, 103, 99, 0),
        v(0x5627, 105, 106, 1),
        v(0x50e7, 108, 107, 0),
        v(0x4b85, 109, 103, 0),
        v(0x5597, 110, 109, 0),
        v(0x504f, 111, 107, 0),
        v(0x5a10, 110, 111, 1),
        v(0x5522, 112, 109, 0),
        v(0x59eb, 112, 111, 1),
        v(0x5a1d, 113, 113, 0),
    ]
};

/// The statistics bin of the fixed probability estimate.
const FIXED: u8 = 113;

/// The arithmetic decoder and the statistics of a scan (T.81, D.2 and F.1.4).
pub(super) struct Arith {
    c: i64,
    a: i64,
    ct: i32,
    dc_stats: [[u8; 64]; 4],
    ac_stats: [[u8; 256]; 4],
    pub(super) dc_context: [usize; 4],
    pub(super) last_dc: [i32; 4],
    fixed: u8,
}

/// The conditioning a scan's tables state (T.81, F.1.4.4).
#[derive(Clone, Copy)]
pub(super) struct Conditioning {
    pub(super) dc: (u8, u8),
    pub(super) ac: u8,
}

impl Arith {
    pub(super) fn new() -> Self {
        Self {
            c: 0,
            a: 0,
            ct: -16,
            dc_stats: [[0; 64]; 4],
            ac_stats: [[0; 256]; 4],
            dc_context: [0; 4],
            last_dc: [0; 4],
            fixed: FIXED,
        }
    }

    /// Clears the statistics `tables` name and restarts the decoder, as a scan's start and
    /// a restart marker do; `dc` and `ac` say which of the two kinds the scan codes.
    pub(super) fn reset(&mut self, tables: &[(usize, usize)], dc: bool, ac: bool) {
        for (ci, &(dt, at)) in tables.iter().enumerate() {
            if dc {
                self.dc_stats[dt] = [0; 64];
                self.last_dc[ci] = 0;
                self.dc_context[ci] = 0;
            }
            if ac {
                self.ac_stats[at] = [0; 256];
            }
        }
        self.c = 0;
        self.a = 0;
        self.ct = -16;
    }

    /// One binary decision of statistics bin `st` (libjpeg's `arith_decode`).
    fn decode(&mut self, src: &mut Source<'_>, st: &mut u8) -> u8 {
        while self.a < 0x8000 {
            self.ct -= 1;
            if self.ct < 0 {
                self.c = (self.c << 8) | i64::from(src.byte());
                self.ct += 8;
                if self.ct < 0 {
                    self.ct += 1;
                    if self.ct == 0 {
                        // Two initial bytes read: A becomes 0x10000 below.
                        self.a = 0x8000;
                    }
                }
            }
            self.a <<= 1;
        }
        let sv = *st;
        let entry = QE[usize::from(sv & 0x7F)];
        let nl = (entry & 0xFF) as u8;
        let nm = ((entry >> 8) & 0xFF) as u8;
        let qe = i64::from(entry >> 16);
        let mut sv = sv;
        self.a -= qe;
        let temp = self.a << self.ct;
        if self.c >= temp {
            self.c -= temp;
            if self.a < qe {
                self.a = qe;
                *st = (sv & 0x80) ^ nm;
            } else {
                self.a = qe;
                *st = (sv & 0x80) ^ nl;
                sv ^= 0x80;
            }
        } else if self.a < 0x8000 {
            if self.a < qe {
                *st = (sv & 0x80) ^ nl;
                sv ^= 0x80;
            } else {
                *st = (sv & 0x80) ^ nm;
            }
        }
        sv >> 7
    }

    fn fixed_bit(&mut self, src: &mut Source<'_>) -> u8 {
        let mut st = self.fixed;
        let bit = self.decode(src, &mut st);
        self.fixed = st;
        bit
    }

    fn dc_bin(&mut self, src: &mut Source<'_>, table: usize, bin: usize) -> u8 {
        let mut st = self.dc_stats[table][bin];
        let bit = self.decode(src, &mut st);
        self.dc_stats[table][bin] = st;
        bit
    }

    fn ac_bin(&mut self, src: &mut Source<'_>, table: usize, bin: usize) -> u8 {
        let mut st = self.ac_stats[table][bin];
        let bit = self.decode(src, &mut st);
        self.ac_stats[table][bin] = st;
        bit
    }

    /// The DC difference of scan component `ci` decoded with table `tbl`, its context moved
    /// on, and the running value returned (T.81, F.2.4.1); `None` for a bad code.
    fn dc(
        &mut self,
        src: &mut Source<'_>,
        ci: usize,
        tbl: usize,
        cond: Conditioning,
    ) -> Option<i32> {
        let s0 = self.dc_context[ci];
        if self.dc_bin(src, tbl, s0) == 0 {
            self.dc_context[ci] = 0;
            return Some(dc_value(self.last_dc[ci]));
        }
        let sign = usize::from(self.dc_bin(src, tbl, s0 + 1));
        let mut st = s0 + 2 + sign;
        let mut m = i32::from(self.dc_bin(src, tbl, st));
        if m != 0 {
            st = 20;
            while self.dc_bin(src, tbl, st) != 0 {
                m <<= 1;
                if m == 0x8000 {
                    return None;
                }
                st += 1;
            }
        }
        let (l, u) = cond.dc;
        self.dc_context[ci] = if m < (1 << l) >> 1 {
            0
        } else if m > (1 << u) >> 1 {
            12 + sign * 4
        } else {
            4 + sign * 4
        };
        let mut v = m;
        st += 14;
        while {
            m >>= 1;
            m != 0
        } {
            if self.dc_bin(src, tbl, st) != 0 {
                v |= m;
            }
        }
        v += 1;
        if sign != 0 {
            v = -v;
        }
        self.last_dc[ci] = (self.last_dc[ci] + v) & 0xFFFF;
        Some(dc_value(self.last_dc[ci]))
    }

    /// AC coefficients `ss` to `se` of a block into `block`, each shifted by `al`
    /// (T.81, F.2.4.2); false for a bad code.
    fn ac(
        &mut self,
        src: &mut Source<'_>,
        tbl: usize,
        cond: Conditioning,
        (ss, se, al): (usize, usize, u8),
        block: &mut [i32; 64],
    ) -> bool {
        let mut k = ss;
        while k <= se {
            let mut st = 3 * (k - 1);
            if self.ac_bin(src, tbl, st) != 0 {
                break;
            }
            while self.ac_bin(src, tbl, st + 1) == 0 {
                st += 3;
                k += 1;
                if k > se {
                    return false;
                }
            }
            let sign = self.fixed_bit(src);
            st += 2;
            let mut m = i32::from(self.ac_bin(src, tbl, st));
            if m != 0 && self.ac_bin(src, tbl, st) != 0 {
                m <<= 1;
                st = if k <= usize::from(cond.ac) { 189 } else { 217 };
                while self.ac_bin(src, tbl, st) != 0 {
                    m <<= 1;
                    if m == 0x8000 {
                        return false;
                    }
                    st += 1;
                }
            }
            let mut v = m;
            st += 14;
            while {
                m >>= 1;
                m != 0
            } {
                if self.ac_bin(src, tbl, st) != 0 {
                    v |= m;
                }
            }
            v += 1;
            if sign != 0 {
                v = -v;
            }
            block[ZIGZAG[k]] = v.wrapping_shl(u32::from(al));
            k += 1;
        }
        true
    }

    /// One block of a sequential scan.
    pub(super) fn sequential(
        &mut self,
        src: &mut Source<'_>,
        ci: usize,
        tables: (usize, usize),
        cond: Conditioning,
        block: &mut [i32; 64],
    ) -> Result<(), String> {
        let dc = self.dc(src, ci, tables.0, cond).ok_or_else(bad)?;
        block[0] = dc;
        if self.ac(src, tables.1, cond, (1, 63, 0), block) {
            Ok(())
        } else {
            Err(bad())
        }
    }

    /// One block's DC coefficient of a progressive scan's first pass.
    pub(super) fn dc_first(
        &mut self,
        src: &mut Source<'_>,
        ci: usize,
        tbl: usize,
        cond: Conditioning,
        al: u8,
        block: &mut [i32; 64],
    ) -> Result<(), String> {
        let dc = self.dc(src, ci, tbl, cond).ok_or_else(bad)?;
        block[0] = dc.wrapping_shl(u32::from(al));
        Ok(())
    }

    /// One block's DC refinement bit.
    pub(super) fn dc_refine(&mut self, src: &mut Source<'_>, al: u8, block: &mut [i32; 64]) {
        if self.fixed_bit(src) != 0 {
            block[0] |= 1 << al;
        }
    }

    /// One block's AC coefficients of a progressive scan's first pass.
    pub(super) fn ac_first(
        &mut self,
        src: &mut Source<'_>,
        tbl: usize,
        cond: Conditioning,
        band: (usize, usize, u8),
        block: &mut [i32; 64],
    ) -> Result<(), String> {
        if self.ac(src, tbl, cond, band, block) {
            Ok(())
        } else {
            Err(bad())
        }
    }

    /// One block's AC refinement of a progressive scan (libjpeg's `decode_mcu_AC_refine`).
    pub(super) fn ac_refine(
        &mut self,
        src: &mut Source<'_>,
        tbl: usize,
        (ss, se, al): (usize, usize, u8),
        block: &mut [i32; 64],
    ) -> Result<(), String> {
        let p1 = 1i32 << al;
        let m1 = -1i32 << al;
        // The previous stage's end of block.
        let mut kex = se;
        while kex > 0 && block[ZIGZAG[kex]] == 0 {
            kex -= 1;
        }
        let mut k = ss;
        while k <= se {
            let mut st = 3 * (k - 1);
            if k > kex && self.ac_bin(src, tbl, st) != 0 {
                break;
            }
            loop {
                let coef = block[ZIGZAG[k]];
                if coef != 0 {
                    if self.ac_bin(src, tbl, st + 2) != 0 {
                        block[ZIGZAG[k]] = if coef < 0 { coef + m1 } else { coef + p1 };
                    }
                    break;
                }
                if self.ac_bin(src, tbl, st + 1) != 0 {
                    block[ZIGZAG[k]] = if self.fixed_bit(src) != 0 { m1 } else { p1 };
                    break;
                }
                st += 3;
                k += 1;
                if k > se {
                    return Err(bad());
                }
            }
            k += 1;
        }
        Ok(())
    }
}

/// The running DC value, kept modulo 2^16, as the signed 16-bit coefficient libjpeg stores.
fn dc_value(v: i32) -> i32 {
    i32::from(u16::try_from(v & 0xFFFF).unwrap_or(0).cast_signed())
}

fn bad() -> String {
    String::from("an invalid arithmetic code")
}

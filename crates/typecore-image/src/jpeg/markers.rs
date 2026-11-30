//! A JPEG file's markers: the frame, the tables, and each scan's header with where its
//! entropy-coded data starts (ITU-T T.81, B.2).

use super::huffman::Table;

/// How the frame's samples are coded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Process {
    /// A DCT frame, sequential or progressive, Huffman or arithmetic coded.
    Dct { progressive: bool, arithmetic: bool },
    /// A lossless frame, Huffman coded.
    Lossless,
}

/// One component of the frame.
#[derive(Clone, Debug)]
pub(super) struct Component {
    pub(super) id: u8,
    pub(super) h: usize,
    pub(super) v: usize,
    pub(super) tq: usize,
}

/// The frame header.
#[derive(Clone, Debug)]
pub(super) struct Frame {
    pub(super) precision: u8,
    pub(super) width: usize,
    pub(super) height: usize,
    pub(super) components: Vec<Component>,
    pub(super) process: Process,
}

/// One component of a scan: the frame component it codes and its tables.
#[derive(Clone, Copy, Debug)]
pub(super) struct ScanComponent {
    pub(super) index: usize,
    pub(super) dc: usize,
    pub(super) ac: usize,
}

/// A scan header and where its entropy-coded data starts.
#[derive(Clone, Debug)]
pub(super) struct Scan {
    pub(super) components: Vec<ScanComponent>,
    pub(super) ss: usize,
    pub(super) se: usize,
    pub(super) ah: u8,
    pub(super) al: u8,
    pub(super) data: usize,
}

/// The tables and settings a scan reads, as the markers before it left them.
#[derive(Clone, Debug)]
pub(super) struct Tables {
    pub(super) quant: [Option<[u16; 64]>; 4],
    pub(super) dc: [Option<Table>; 4],
    pub(super) ac: [Option<Table>; 4],
    /// The DC conditioning bounds (L, U) and the AC conditioning bound (K) of each
    /// arithmetic table (T.81, F.1.4.4).
    pub(super) arith_dc: [(u8, u8); 4],
    pub(super) arith_ac: [u8; 4],
    pub(super) restart: usize,
    /// The colour transform an Adobe APP14 segment states.
    pub(super) adobe: Option<u8>,
    pub(super) jfif: bool,
}

impl Default for Tables {
    fn default() -> Self {
        Self {
            quant: [None; 4],
            dc: [None, None, None, None],
            ac: [None, None, None, None],
            arith_dc: [(0, 1); 4],
            arith_ac: [5; 4],
            restart: 0,
            adobe: None,
            jfif: false,
        }
    }
}

/// A marker segment's content, or a scan.
pub(super) enum Segment {
    Frame(Frame),
    Scan(Scan),
    End,
}

/// The zigzag order: entry `k` is the natural (row-major) index of coefficient `k`.
pub(super) const ZIGZAG: [usize; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20,
    13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59,
    52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

fn be16(data: &[u8], at: usize) -> Result<usize, String> {
    data.get(at..at + 2)
        .map(|b| usize::from(u16::from_be_bytes([b[0], b[1]])))
        .ok_or_else(|| String::from("truncated marker segment"))
}

/// The next segment from `at`, updating `tables` with every table and setting it passes,
/// and `at` past what it read; a scan's data is left for the entropy decoder.
pub(super) fn next(data: &[u8], at: &mut usize, tables: &mut Tables) -> Result<Segment, String> {
    loop {
        // Fill bytes and stray data before a marker are passed over.
        while *at < data.len() && data[*at] != 0xFF {
            *at += 1;
        }
        while *at < data.len() && data[*at] == 0xFF {
            *at += 1;
        }
        let Some(&marker) = data.get(*at) else {
            return Ok(Segment::End);
        };
        *at += 1;
        match marker {
            0x00 | 0xD8 | 0x01 | 0xD0..=0xD7 => continue,
            0xD9 => return Ok(Segment::End),
            _ => {}
        }
        let length = be16(data, *at)?;
        if length < 2 {
            return Err(String::from(
                "a marker segment shorter than its length field",
            ));
        }
        let body = data
            .get(*at + 2..*at + length)
            .ok_or_else(|| String::from("truncated marker segment"))?;
        *at += length;
        match marker {
            0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF => {
                return frame(marker, body).map(Segment::Frame);
            }
            0xC4 => huffman_tables(body, tables)?,
            0xCC => arith_conditioning(body, tables)?,
            0xDB => quant_tables(body, tables)?,
            0xDD => tables.restart = be16(body, 0)?,
            0xDA => return scan(body, *at).map(Segment::Scan),
            0xE0 if body.starts_with(b"JFIF\0") => tables.jfif = true,
            0xEE if body.starts_with(b"Adobe") && body.len() >= 12 => {
                tables.adobe = Some(body[11]);
            }
            _ => {}
        }
    }
}

fn frame(marker: u8, body: &[u8]) -> Result<Frame, String> {
    let process = match marker {
        0xC0 | 0xC1 => Process::Dct {
            progressive: false,
            arithmetic: false,
        },
        0xC2 => Process::Dct {
            progressive: true,
            arithmetic: false,
        },
        0xC3 => Process::Lossless,
        0xC9 => Process::Dct {
            progressive: false,
            arithmetic: true,
        },
        0xCA => Process::Dct {
            progressive: true,
            arithmetic: true,
        },
        0xCB => return Err(String::from("lossless arithmetic coding is not decoded")),
        _ => return Err(String::from("hierarchical JPEG frames are not decoded")),
    };
    if body.len() < 6 {
        return Err(String::from("truncated frame header"));
    }
    let precision = body[0];
    let valid = match process {
        Process::Dct { .. } => matches!(precision, 8 | 12),
        Process::Lossless => (2..=16).contains(&precision),
    };
    if !valid {
        return Err(format!(
            "a {precision}-bit sample precision is not valid for this frame"
        ));
    }
    let height = be16(body, 1)?;
    let width = be16(body, 3)?;
    if width == 0 || height == 0 {
        // A height of zero defined by a DNL marker is not decoded.
        return Err(String::from("a frame without a stated size"));
    }
    let count = usize::from(body[5]);
    if count == 0 || count > 4 || body.len() < 6 + 3 * count {
        return Err(String::from("a frame header of an invalid component count"));
    }
    let mut components = Vec::with_capacity(count);
    for i in 0..count {
        let c = &body[6 + 3 * i..9 + 3 * i];
        let (h, v) = (usize::from(c[1] >> 4), usize::from(c[1] & 15));
        if !(1..=4).contains(&h) || !(1..=4).contains(&v) || c[2] > 3 {
            return Err(String::from("a component of invalid sampling or table"));
        }
        components.push(Component {
            id: c[0],
            h,
            v,
            tq: usize::from(c[2]),
        });
    }
    Ok(Frame {
        precision,
        width,
        height,
        components,
        process,
    })
}

fn huffman_tables(mut body: &[u8], tables: &mut Tables) -> Result<(), String> {
    while !body.is_empty() {
        if body.len() < 17 {
            return Err(String::from("truncated Huffman table"));
        }
        let (class, id) = (body[0] >> 4, usize::from(body[0] & 15));
        if class > 1 || id > 3 {
            return Err(String::from("a Huffman table of invalid class or id"));
        }
        let counts: [u8; 16] = body[1..17]
            .try_into()
            .map_err(|_| String::from("truncated Huffman table"))?;
        let total: usize = counts.iter().map(|&c| usize::from(c)).sum();
        let values = body
            .get(17..17 + total)
            .ok_or_else(|| String::from("truncated Huffman table"))?;
        let table = Table::new(&counts, values)?;
        if class == 0 {
            tables.dc[id] = Some(table);
        } else {
            tables.ac[id] = Some(table);
        }
        body = &body[17 + total..];
    }
    Ok(())
}

fn arith_conditioning(body: &[u8], tables: &mut Tables) -> Result<(), String> {
    for pair in body.chunks(2) {
        let [tc_tb, cs] = pair else {
            return Err(String::from("truncated arithmetic conditioning table"));
        };
        let (class, id) = (tc_tb >> 4, usize::from(tc_tb & 15));
        if id > 3 {
            return Err(String::from(
                "an arithmetic conditioning table of invalid id",
            ));
        }
        match class {
            0 => {
                let (l, u) = (cs & 15, cs >> 4);
                if l > u {
                    return Err(String::from("DC conditioning bounds out of order"));
                }
                tables.arith_dc[id] = (l, u);
            }
            1 => {
                if !(1..=63).contains(cs) {
                    return Err(String::from("an AC conditioning bound out of range"));
                }
                tables.arith_ac[id] = *cs;
            }
            _ => {
                return Err(String::from(
                    "an arithmetic conditioning table of invalid class",
                ));
            }
        }
    }
    Ok(())
}

fn quant_tables(mut body: &[u8], tables: &mut Tables) -> Result<(), String> {
    while !body.is_empty() {
        let (precision, id) = (body[0] >> 4, usize::from(body[0] & 15));
        if id > 3 || precision > 1 {
            return Err(String::from(
                "a quantization table of invalid id or precision",
            ));
        }
        let size = if precision == 0 { 64 } else { 128 };
        let values = body
            .get(1..1 + size)
            .ok_or_else(|| String::from("truncated quantization table"))?;
        let mut table = [0u16; 64];
        for (k, natural) in ZIGZAG.iter().enumerate() {
            table[*natural] = if precision == 0 {
                u16::from(values[k])
            } else {
                u16::from_be_bytes([values[2 * k], values[2 * k + 1]])
            };
        }
        tables.quant[id] = Some(table);
        body = &body[1 + size..];
    }
    Ok(())
}

fn scan(body: &[u8], data: usize) -> Result<Scan, String> {
    let count = usize::from(
        *body
            .first()
            .ok_or_else(|| String::from("empty scan header"))?,
    );
    if count == 0 || count > 4 || body.len() != 4 + 2 * count {
        return Err(String::from("a scan header of an invalid component count"));
    }
    let mut components = Vec::with_capacity(count);
    for i in 0..count {
        let (id, tables) = (body[1 + 2 * i], body[2 + 2 * i]);
        let (dc, ac) = (usize::from(tables >> 4), usize::from(tables & 15));
        if dc > 3 || ac > 3 {
            return Err(String::from("a scan component of an invalid table"));
        }
        // The id is resolved against the frame by the caller.
        components.push(ScanComponent {
            index: usize::from(id),
            dc,
            ac,
        });
    }
    let rest = &body[1 + 2 * count..];
    Ok(Scan {
        components,
        ss: usize::from(rest[0]),
        se: usize::from(rest[1]),
        ah: rest[2] >> 4,
        al: rest[2] & 15,
        data,
    })
}

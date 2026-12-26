//! A JPEG decoder for the coding processes `zune-jpeg` refuses: 12-bit DCT frames
//! (sequential and progressive), arithmetic coded DCT frames at 8 and 12 bits (sequential
//! and progressive), and lossless frames of 2 to 16 bits, Huffman coded (ITU-T T.81).
//! PowerPoint draws each of them (`testing/powerpoint-probes/frames-and-pictures`, `jpeg`).
//! Lossless arithmetic coding and hierarchical frames are refused: no encoder at hand writes
//! them, and PowerPoint was not measured with them.
//!
//! The decoder follows libjpeg (libjpeg-turbo 3) step for step and in integers only, so the
//! same file gives the same pixels everywhere: the accurate integer inverse DCT
//! (`jidctint.c`), the triangle filter for halved chroma (`jdsample.c`) and the fixed-point
//! YCbCr conversion (`jdcolor.c`). A sample of more than 8 bits is returned at 16 bits.
//!
//! A picture past the budget is decoded reduced, as `djpeg -scale 1/2`, `1/4` or `1/8`
//! decodes it: the full-resolution component's blocks go through the reduced-size inverse
//! DCT (`jidctred.c`) to 4, 2 or 1 samples a side, and a subsampled component's blocks through
//! one twice or four times larger, as far as that keeps its samples a whole fraction of the
//! output's (`jdmaster.c`), so a 4:2:0 or 4:2:2 frame's chroma comes out at the output's size
//! and is not upsampled; a component left coarser is upsampled from there (the triangle filter
//! while its blocks keep more than one sample, replication at one). The colour is converted at
//! the reduced size. A picture needing more than an eighth sums those samples further, every
//! component by the same `2^rest` on the output's grid. Every DCT process reaches this path,
//! the 8-bit Huffman coded ones included (decoded here only when reduced). A sequential frame
//! transforms each block as it is decoded and keeps no coefficients, only its reduced samples;
//! a progressive frame keeps every coefficient (two bytes each) until its last scan, so it is
//! refused past [`crate::MAX_HELD_PIXELS`]. A
//! lossless frame is decoded whole within the same bound and then reduced.
//!
//! The work a file can ask for is bounded by its frame, not by its data: a frame stating
//! more than [`MAX_FRAME_PIXELS`] is refused, a frame holds at most [`MAX_SCANS`] scans, and
//! a sequential or lossless scan naming a component a scan already coded is passed over.
//! Huffman coded data that ends before its scan does leaves the scan's remaining blocks, up
//! to the next restart, as the earlier scans left them, and no work is done for them: in a
//! sequential frame they show the centre value, mid-grey, as PowerPoint 16.114 and libjpeg
//! draw a picture cut short (`testing/powerpoint-probes/jpeg-ends`).
//!
//! The fixtures its tests read are written by libjpeg-turbo 3's `cjpeg` from the 64 by 64
//! picture `tests::source` describes, saved as PPM:
//! `cjpeg [-arithmetic] [-progressive] [-precision 12] [-lossless 1] source.ppm`.

mod arith;
mod color;
mod huffman;
mod idct;
mod lossless;
mod markers;

#[cfg(test)]
mod tests;

use crate::reduce::{self, Plan, Within, halved};
use crate::{ImageError, Pixels, Samples, check_held};
use arith::{Arith, Conditioning};
use color::Plane;
use huffman::{HuffmanState, Source};
use markers::{Frame, Process, Scan, Segment, Tables};

/// The most pixels a DCT frame may state: a frame stating more is refused before any scan is
/// read, so a small file claiming a far larger picture costs work bounded by this. PowerPoint
/// 16.114 drew a 10000 by 10000 frame and a 12000 by 500 one (`testing/powerpoint-probes/
/// jpeg-ends`); it refused a 30000 by 30000 one, and a frame of more than 10000 pixels a side
/// holding 200 bytes of entropy-coded data, which this bound does not follow.
const MAX_FRAME_PIXELS: u64 = 1 << 27;

/// The most scans a frame may hold, as many as `zune-jpeg` takes in a progressive frame (its
/// default), so both decoders refuse the same files; each scan visits at most every block of
/// the frame once.
const MAX_SCANS: usize = 100;

/// The decoded frame so far: each component's coefficients or samples.
struct Image {
    frame: Frame,
    hmax: usize,
    vmax: usize,
    /// The picture's reduction, `k` halvings: for a DCT frame, at most 3 of them taken by
    /// the inverse DCT and `rest` by summing its samples.
    plan: Plan,
    rest: u32,
    /// For each component: its coefficient blocks (progressive DCT), its reduced samples
    /// (DCT) or its samples (lossless), its quantization table once a scan latches it, and
    /// its size in blocks or samples.
    parts: Vec<Part>,
    /// The scans read so far.
    scans: usize,
    /// For a sequential or lossless frame, each component a scan has coded: T.81 codes each
    /// once, and a scan naming one again is not decoded.
    coded: Vec<bool>,
}

struct Part {
    coefs: Vec<[i16; 64]>,
    samples: Vec<u16>,
    store: Store,
    /// The halvings this component's inverse DCT takes, and the factors its reduced samples
    /// are upsampled by across and down.
    shift: u32,
    ratio: (usize, usize),
    quant: Option<[u16; 64]>,
    /// The component's true width and height in samples.
    width: usize,
    height: usize,
    /// The blocks a non-interleaved scan covers, and the blocks stored (whole MCUs).
    blocks_w: usize,
    blocks_h: usize,
    stored_w: usize,
    stored_h: usize,
}

/// A DCT component's samples at the reduced size.
enum Store {
    None,
    /// The inverse DCT's samples, every stored block's, rows of `stride`.
    Samples {
        stride: usize,
        data: Vec<u16>,
    },
    /// Sums of the inverse DCT's one-sample blocks (`scaled_w` by `scaled_h` within the
    /// component), each over `2^rest_x` across and `2^rest_y` down of them, `width` by
    /// `height`; each block's sample stands in for `zero`, the sample it starts as.
    Sums {
        width: usize,
        height: usize,
        scaled_w: usize,
        scaled_h: usize,
        rest_x: u32,
        rest_y: u32,
        zero: u16,
        data: Vec<u32>,
    },
}

/// The `rest` halvings past an eighth split, for a component whose reduced samples are still
/// upsampled by `factor` along one axis (a sampling the inverse DCT could not bring to the
/// output's size, see [`component_scale`]), into the halvings its samples are summed by and
/// the factor left to upsample by: its samples already cover `factor` output samples, so they
/// are summed only as far as the output's grid and not coarser; a factor that is no power of
/// two is summed by `rest` and upsampled by itself. At factor 1 every component is summed by
/// `rest`.
fn split(rest: u32, factor: usize) -> (u32, usize) {
    if !factor.is_power_of_two() {
        return (rest, factor);
    }
    let held = factor.trailing_zeros();
    if held >= rest {
        (0, factor >> rest)
    } else {
        (rest - held, 1)
    }
}

/// The MCU decoding resumes at once the data ended at MCU `n` of `count`: the next restart
/// interval's first when the data ended at a restart marker, the scan's end otherwise.
fn next_restart(n: usize, count: usize, restart: usize, marker: Option<u8>) -> usize {
    match marker {
        Some(0xD0..=0xD7) if restart > 0 => ((n / restart) + 1) * restart,
        _ => count,
    }
    .min(count)
}

/// How many of the `side` samples along an axis the `n`th sum over `2^rest` of them covers.
fn covered(n: usize, side: usize, rest: u32) -> usize {
    side.saturating_sub(n << rest).min(1 << rest)
}

fn side(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

impl Part {
    /// The store a DCT component's reduced samples are written to, every sample starting as a
    /// block of zero coefficients transforms it: a block no scan codes, or one a scan's data
    /// ended before, shows the centre value (mid-grey in a colour picture), as PowerPoint
    /// 16.114 and libjpeg draw a picture cut short (`testing/powerpoint-probes/jpeg-ends`).
    fn new_store(&self, rest: u32, precision: u8) -> Store {
        let (shift, factors) = (self.shift, self.ratio);
        let size = 8 >> shift;
        let zero = idct::zero_block_sample(precision);
        if rest == 0 {
            let stride = self.stored_w * size;
            return Store::Samples {
                stride,
                data: vec![zero; stride * self.stored_h * size],
            };
        }
        let scaled_w = halved(side(self.width), shift) as usize;
        let scaled_h = halved(side(self.height), shift) as usize;
        let (rest_x, rest_y) = (split(rest, factors.0).0, split(rest, factors.1).0);
        let width = halved(side(scaled_w), rest_x) as usize;
        let height = halved(side(scaled_h), rest_y) as usize;
        let mut data = Vec::with_capacity(width * height);
        for y in 0..height {
            for x in 0..width {
                let count = covered(x, scaled_w, rest_x) * covered(y, scaled_h, rest_y);
                data.push(u32::from(zero) * side(count));
            }
        }
        Store::Sums {
            width,
            height,
            scaled_w,
            scaled_h,
            rest_x,
            rest_y,
            zero,
            data,
        }
    }

    /// Block `at`'s coefficients transformed into the store.
    fn put_block(&mut self, at: usize, coef: &[i32; 64], precision: u8) {
        let shift = self.shift;
        let quant = self.quant.unwrap_or([1; 64]);
        let size = 8 >> shift;
        let (bx, by) = (at % self.stored_w, at / self.stored_w);
        match &mut self.store {
            Store::Samples { stride, data } => {
                let at = by * size * *stride + bx * size;
                idct::idct_scaled(coef, &quant, precision, shift, data, at, *stride);
            }
            Store::Sums {
                width,
                scaled_w,
                scaled_h,
                rest_x,
                rest_y,
                zero,
                data,
                ..
            } => {
                let mut block = [0u16; 64];
                idct::idct_scaled(coef, &quant, precision, shift, &mut block, 0, size);
                for y in 0..size {
                    for x in 0..size {
                        let (px, py) = (bx * size + x, by * size + y);
                        if px < *scaled_w && py < *scaled_h {
                            let sum = &mut data[(py >> *rest_y) * *width + (px >> *rest_x)];
                            // A block is put once, so the sum still holds its starting sample.
                            *sum = (*sum + u32::from(block[y * size + x]))
                                .saturating_sub(u32::from(*zero));
                        }
                    }
                }
            }
            Store::None => {}
        }
    }

    /// The reduced samples as a plane.
    fn into_plane(self) -> Plane {
        let shift = self.shift;
        match self.store {
            Store::Samples { stride, data } => Plane {
                width: halved(side(self.width), shift) as usize,
                height: halved(side(self.height), shift) as usize,
                stride,
                samples: data,
            },
            Store::Sums {
                width,
                height,
                scaled_w,
                scaled_h,
                rest_x,
                rest_y,
                data,
                ..
            } => {
                let mut samples = Vec::with_capacity(data.len());
                for y in 0..height {
                    for x in 0..width {
                        let count =
                            side(covered(x, scaled_w, rest_x) * covered(y, scaled_h, rest_y))
                                .max(1);
                        let sum = data[y * width + x];
                        samples.push(u16::try_from((sum + count / 2) / count).unwrap_or(u16::MAX));
                    }
                }
                Plane {
                    width,
                    height,
                    stride: width,
                    samples,
                }
            }
            Store::None => Plane {
                width: 0,
                height: 0,
                stride: 0,
                samples: Vec::new(),
            },
        }
    }
}

/// A component's inverse DCT halvings and upsampling factors when the frame's are `shift`:
/// libjpeg scales a subsampled component's inverse DCT up instead of upsampling it, doubling
/// its block size while that keeps its samples a whole fraction of the output's
/// (`jdmaster.c`, `jpeg_calc_output_dimensions`), so a 4:2:0 frame decoded at a half
/// transforms its chroma blocks whole and upsamples nothing.
fn component_scale(
    shift: u32,
    max: (usize, usize),
    factor: (usize, usize),
) -> (u32, (usize, usize)) {
    let least = 8 >> shift;
    let mut size = least;
    while size < 8
        && (max.0 * least).is_multiple_of(factor.0 * size * 2)
        && (max.1 * least).is_multiple_of(factor.1 * size * 2)
    {
        size *= 2;
    }
    let ratio = (
        (max.0 * least / (factor.0 * size)).max(1),
        (max.1 * least / (factor.1 * size)).max(1),
    );
    (size.trailing_zeros().abs_diff(3), ratio)
}

/// A block's coefficients widened for the entropy decoders.
fn widened(block: &[i16; 64]) -> [i32; 64] {
    block.map(i32::from)
}

/// A block's coefficients kept in two bytes each, as libjpeg's `JCOEF` holds them.
fn narrowed(block: &[i32; 64]) -> [i16; 64] {
    block.map(|c| i16::try_from(c.clamp(i32::from(i16::MIN), i32::from(i16::MAX))).unwrap_or(0))
}

fn malformed(cause: impl Into<String>) -> ImageError {
    ImageError::Malformed(cause.into())
}

/// The pixels of a JPEG file, reduced to at most `budget` pixels.
///
/// # Errors
///
/// [`ImageError::Malformed`] for a file this decoder cannot read, [`ImageError::TooLarge`]
/// for a side past 65535 or a progressive or lossless frame past
/// [`crate::MAX_HELD_PIXELS`], [`ImageError::Empty`] for a frame of no pixels.
pub(crate) fn decode(data: &[u8], budget: Within) -> Result<Pixels, ImageError> {
    if !data.starts_with(&[0xFF, 0xD8]) {
        return Err(malformed("not a JPEG: no SOI marker"));
    }
    let mut at = 2;
    let mut tables = Tables::default();
    let mut image: Option<Image> = None;
    loop {
        match markers::next(data, &mut at, &mut tables).map_err(malformed)? {
            Segment::Frame(frame) => {
                if image.is_some() {
                    return Err(malformed("a second frame"));
                }
                image = Some(Image::new(frame, budget)?);
            }
            Segment::Scan(scan) => {
                let image = image
                    .as_mut()
                    .ok_or_else(|| malformed("a scan before the frame"))?;
                at = image.scan(data, &scan, &tables).map_err(malformed)?;
            }
            Segment::End => break,
        }
    }
    let image = image.ok_or_else(|| malformed("no frame"))?;
    image.pixels(&tables)
}

impl Image {
    fn new(frame: Frame, budget: Within) -> Result<Self, ImageError> {
        let (width, height) = (frame.width, frame.height);
        let (w, h) = (side(width), side(height));
        if u64::from(w) * u64::from(h) > MAX_FRAME_PIXELS {
            return Err(ImageError::TooLarge {
                width: w,
                height: h,
            });
        }
        let plan = reduce::plan(w, h, budget)?;
        let (shift, rest) = match frame.process {
            Process::Dct { progressive, .. } => {
                if progressive {
                    check_held(w, h)?;
                }
                (plan.shift.min(3), plan.shift.saturating_sub(3))
            }
            Process::Lossless => {
                check_held(w, h)?;
                (0, 0)
            }
        };
        let hmax = frame.components.iter().map(|c| c.h).max().unwrap_or(1);
        let vmax = frame.components.iter().map(|c| c.v).max().unwrap_or(1);
        let unit = match frame.process {
            Process::Dct { .. } => 8,
            Process::Lossless => 1,
        };
        let mcux = width.div_ceil(unit * hmax);
        let mcuy = height.div_ceil(unit * vmax);
        let mut parts: Vec<Part> = frame
            .components
            .iter()
            .map(|c| {
                let cw = (width * c.h).div_ceil(hmax);
                let ch = (height * c.v).div_ceil(vmax);
                let (stored_w, stored_h) = (mcux * c.h, mcuy * c.v);
                let lossless = matches!(frame.process, Process::Lossless);
                let (part_shift, ratio) = if lossless {
                    (0, (hmax / c.h, vmax / c.v))
                } else {
                    component_scale(shift, (hmax, vmax), (c.h, c.v))
                };
                Part {
                    coefs: Vec::new(),
                    samples: if lossless {
                        vec![0; stored_w * stored_h]
                    } else {
                        Vec::new()
                    },
                    store: Store::None,
                    shift: part_shift,
                    ratio,
                    quant: None,
                    width: cw,
                    height: ch,
                    blocks_w: cw.div_ceil(unit),
                    blocks_h: ch.div_ceil(unit),
                    stored_w,
                    stored_h,
                }
            })
            .collect();
        if let Process::Dct { progressive, .. } = frame.process {
            for part in &mut parts {
                if progressive {
                    part.coefs = vec![[0; 64]; part.stored_w * part.stored_h];
                } else {
                    part.store = part.new_store(rest, frame.precision);
                }
            }
        }
        let coded = vec![false; parts.len()];
        Ok(Self {
            frame,
            hmax,
            vmax,
            plan,
            rest,
            parts,
            scans: 0,
            coded,
        })
    }

    /// Decodes `scan` (its data in `data`) into the parts; where the next marker stands.
    fn scan(&mut self, data: &[u8], scan: &Scan, tables: &Tables) -> Result<usize, String> {
        self.scans += 1;
        if self.scans > MAX_SCANS {
            return Err(format!("more than {MAX_SCANS} scans"));
        }
        let mut comps = Vec::with_capacity(scan.components.len());
        for sc in &scan.components {
            let index = self
                .frame
                .components
                .iter()
                .position(|c| usize::from(c.id) == sc.index)
                .ok_or_else(|| String::from("a scan names a component the frame lacks"))?;
            comps.push((index, sc.dc, sc.ac));
        }
        for &(index, _, _) in &comps {
            let part = &mut self.parts[index];
            if part.quant.is_none() && matches!(self.frame.process, Process::Dct { .. }) {
                let tq = self.frame.components[index].tq;
                part.quant = Some(
                    tables.quant[tq].ok_or_else(|| String::from("a missing quantization table"))?,
                );
            }
        }
        let mut src = Source::new(data, scan.data);
        let once = !matches!(
            self.frame.process,
            Process::Dct {
                progressive: true,
                ..
            }
        );
        if once && comps.iter().any(|&(index, ..)| self.coded[index]) {
            return Ok(src.end());
        }
        match self.frame.process {
            Process::Dct {
                progressive,
                arithmetic,
            } => {
                self.dct_scan(&mut src, scan, &comps, tables, progressive, arithmetic)?;
            }
            Process::Lossless => self.lossless_scan(&mut src, scan, &comps, tables)?,
        }
        if once {
            for &(index, ..) in &comps {
                self.coded[index] = true;
            }
        }
        Ok(src.end())
    }

    /// How many MCUs a scan of `comps` codes.
    fn mcu_count(&self, comps: &[(usize, usize, usize)]) -> usize {
        if let [(index, ..)] = comps {
            let part = &self.parts[*index];
            return part.blocks_w * part.blocks_h;
        }
        let (mcux, mcuy) = self.mcus();
        mcux * mcuy
    }

    /// The frame's MCUs across and down.
    fn mcus(&self) -> (usize, usize) {
        let unit = match self.frame.process {
            Process::Dct { .. } => 8,
            Process::Lossless => 1,
        };
        (
            self.frame.width.div_ceil(unit * self.hmax),
            self.frame.height.div_ceil(unit * self.vmax),
        )
    }

    /// The blocks of MCU `n` of a scan of `comps` in coding order, into `out`: the scan
    /// component, the part and the block index of each.
    fn mcu_blocks(
        &self,
        comps: &[(usize, usize, usize)],
        n: usize,
        out: &mut Vec<(usize, usize, usize)>,
    ) {
        out.clear();
        if let [(index, ..)] = comps {
            let part = &self.parts[*index];
            let (by, bx) = (n / part.blocks_w.max(1), n % part.blocks_w.max(1));
            out.push((0, *index, by * part.stored_w + bx));
            return;
        }
        let mcux = self.mcus().0.max(1);
        let (my, mx) = (n / mcux, n % mcux);
        for (ci, &(index, ..)) in comps.iter().enumerate() {
            let c = &self.frame.components[index];
            let stored_w = self.parts[index].stored_w;
            for by in 0..c.v {
                for bx in 0..c.h {
                    out.push((ci, index, (my * c.v + by) * stored_w + mx * c.h + bx));
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn dct_scan(
        &mut self,
        src: &mut Source<'_>,
        scan: &Scan,
        comps: &[(usize, usize, usize)],
        tables: &Tables,
        progressive: bool,
        arithmetic: bool,
    ) -> Result<(), String> {
        let (ss, se, ah, al) = (scan.ss, scan.se, scan.ah, scan.al);
        if progressive
            && (se > 63 || ss > se || (ss == 0 && se != 0) || (ss > 0 && comps.len() != 1))
        {
            return Err(String::from("an invalid progressive scan"));
        }
        let band = (ss, se, al);
        let table_ids: Vec<(usize, usize)> = comps.iter().map(|&(_, dc, ac)| (dc, ac)).collect();
        let (clears_dc, clears_ac) = if progressive {
            (ss == 0 && ah == 0, ss != 0)
        } else {
            (true, true)
        };
        let precision = self.frame.precision;
        let mut arith = Arith::new();
        arith.reset(&table_ids, clears_dc, clears_ac);
        let mut huff = HuffmanState::default();
        let mut mcu = Vec::new();
        let count = self.mcu_count(comps);
        let mut n = 0;
        while n < count {
            if tables.restart > 0 && n > 0 && n % tables.restart == 0 {
                src.restart();
                arith.reset(&table_ids, clears_dc, clears_ac);
                huff = HuffmanState::default();
            }
            // Huffman coded data that ended before this MCU leaves it and the MCUs after it,
            // up to the next restart, as the earlier scans left them, as libjpeg does
            // (`jdhuff.c`, `insufficient_data`) and PowerPoint 16.114 draws
            // (`testing/powerpoint-probes/jpeg-ends`). Arithmetic coded data reads zeros past
            // its end by design and is decoded on, as libjpeg does (`jdarith.c`).
            if !arithmetic && src.padded() {
                n = next_restart(n, count, tables.restart, src.marker);
                continue;
            }
            self.mcu_blocks(comps, n, &mut mcu);
            for &(ci, index, block_at) in &mcu {
                let (dc, ac) = table_ids[ci];
                let cond = Conditioning {
                    dc: tables.arith_dc[dc],
                    ac: tables.arith_ac[ac],
                };
                let part = &mut self.parts[index];
                // A progressive frame's block refines what the earlier scans left; a
                // sequential one's starts empty and is transformed once decoded.
                let mut block = if progressive {
                    widened(&part.coefs[block_at])
                } else {
                    [0; 64]
                };
                if arithmetic {
                    match (progressive, ss, ah) {
                        (false, ..) => arith.sequential(src, ci, (dc, ac), cond, &mut block)?,
                        (true, 0, 0) => arith.dc_first(src, ci, dc, cond, al, &mut block)?,
                        (true, 0, _) => arith.dc_refine(src, al, &mut block),
                        (true, _, 0) => arith.ac_first(src, ac, cond, band, &mut block)?,
                        (true, _, _) => arith.ac_refine(src, ac, band, &mut block)?,
                    }
                } else {
                    let dc_table = || {
                        tables.dc[dc]
                            .as_ref()
                            .ok_or_else(|| String::from("a missing DC Huffman table"))
                    };
                    let ac_table = || {
                        tables.ac[ac]
                            .as_ref()
                            .ok_or_else(|| String::from("a missing AC Huffman table"))
                    };
                    match (progressive, ss, ah) {
                        (false, ..) => {
                            huffman::sequential(
                                src,
                                dc_table()?,
                                ac_table()?,
                                &mut huff.dc_pred[ci],
                                &mut block,
                            )?;
                        }
                        (true, 0, 0) => huffman::dc_first(
                            src,
                            dc_table()?,
                            &mut huff.dc_pred[ci],
                            al,
                            &mut block,
                        )?,
                        (true, 0, _) => huffman::dc_refine(src, al, &mut block),
                        (true, _, 0) => {
                            huffman::ac_first(src, ac_table()?, &mut huff, band, &mut block)?;
                        }
                        (true, _, _) => {
                            huffman::ac_refine(src, ac_table()?, &mut huff, band, &mut block)?;
                        }
                    }
                }
                if progressive {
                    part.coefs[block_at] = narrowed(&block);
                } else {
                    part.put_block(block_at, &block, precision);
                }
            }
            n += 1;
        }
        Ok(())
    }

    fn lossless_scan(
        &mut self,
        src: &mut Source<'_>,
        scan: &Scan,
        comps: &[(usize, usize, usize)],
        tables: &Tables,
    ) -> Result<(), String> {
        let predictor = scan.ss;
        if !(1..=7).contains(&predictor) || scan.al >= self.frame.precision {
            return Err(String::from("an invalid lossless scan"));
        }
        let mut diffs: Vec<Vec<i32>> = comps
            .iter()
            .map(|&(index, ..)| vec![0; self.parts[index].samples.len()])
            .collect();
        let count = self.mcu_count(comps);
        let mut mcus_per_row = count;
        if let [(index, ..)] = comps {
            mcus_per_row = self.parts[*index].blocks_w;
        } else if self.hmax > 0 {
            mcus_per_row = self.frame.width.div_ceil(self.hmax);
        }
        let mut mcu = Vec::new();
        let mut n = 0;
        while n < count {
            if tables.restart > 0 && n > 0 && n % tables.restart == 0 {
                src.restart();
            }
            // Differences the data ended before stay zero (`jdlhuff.c`, `insufficient_data`).
            if src.padded() {
                n = next_restart(n, count, tables.restart, src.marker);
                continue;
            }
            self.mcu_blocks(comps, n, &mut mcu);
            for &(ci, _, at) in &mcu {
                let table = tables.dc[comps[ci].1]
                    .as_ref()
                    .ok_or_else(|| String::from("a missing lossless Huffman table"))?;
                diffs[ci][at] = huffman::difference(src, table)?;
            }
            n += 1;
        }
        // A restart interval spans whole MCU rows (T.81, H.1.1).
        let restart_rows = if tables.restart > 0 && mcus_per_row > 0 {
            tables.restart / mcus_per_row
        } else {
            0
        };
        for (ci, &(index, ..)) in comps.iter().enumerate() {
            let v = if comps.len() == 1 {
                1
            } else {
                self.frame.components[index].v
            };
            let part = &mut self.parts[index];
            let d = lossless::Differences {
                diffs: &diffs[ci],
                width: part.width,
                height: part.height,
                stride: part.stored_w,
            };
            let rows = lossless::rebuild(
                &d,
                self.frame.precision,
                predictor,
                scan.al,
                restart_rows * v,
            );
            for y in 0..part.height {
                part.samples[y * part.stored_w..y * part.stored_w + part.width]
                    .copy_from_slice(&rows[y * part.width..(y + 1) * part.width]);
            }
        }
        Ok(())
    }

    /// The decoded parts as RGBA pixels, at the reduced size.
    fn pixels(self, tables: &Tables) -> Result<Pixels, ImageError> {
        let Self {
            frame,
            plan,
            rest,
            parts,
            ..
        } = self;
        let precision = frame.precision;
        let (dct, progressive) = match frame.process {
            Process::Dct { progressive, .. } => (true, progressive),
            Process::Lossless => (false, false),
        };
        // A DCT frame's planes are already reduced; a lossless frame's are whole.
        let (width, height) = if dct {
            (plan.out_width() as usize, plan.out_height() as usize)
        } else {
            (frame.width, frame.height)
        };
        let mut planes = Vec::with_capacity(parts.len());
        for mut part in parts {
            // libjpeg upsamples with its triangle filter only while a block keeps more than
            // one sample (`jdsample.c`, `do_fancy`).
            let fancy = !dct || part.shift < 3;
            let mut factors = part.ratio;
            let plane = if dct {
                if progressive {
                    let coefs = std::mem::take(&mut part.coefs);
                    part.store = part.new_store(rest, precision);
                    for (i, block) in coefs.iter().enumerate() {
                        part.put_block(i, &widened(block), precision);
                    }
                }
                if rest > 0 {
                    factors = (split(rest, factors.0).1, split(rest, factors.1).1);
                }
                part.into_plane()
            } else {
                Plane {
                    width: part.width,
                    height: part.height,
                    stride: part.stored_w,
                    samples: part.samples,
                }
            };
            let full = color::upsample(&plane, factors, width, height, fancy)
                .ok_or_else(|| malformed("sampling factors libjpeg does not upsample"))?;
            planes.push(full);
        }
        let ids: Vec<u8> = frame.components.iter().map(|c| c.id).collect();
        let space = color::space(&ids, tables.jfif, tables.adobe);
        let rgb = color::to_rgb(&planes, space, precision);
        drop(planes);
        let max = (1u32 << precision) - 1;
        let mut samples = if precision <= 8 {
            let level =
                |v: u16| u8::try_from((u32::from(v) * 255 + max / 2) / max).unwrap_or(u8::MAX);
            Samples::Eight(
                rgb.iter()
                    .flat_map(|p| [level(p[0]), level(p[1]), level(p[2]), 255])
                    .collect(),
            )
        } else {
            let level =
                |v: u16| u16::try_from((u32::from(v) * 65_535 + max / 2) / max).unwrap_or(u16::MAX);
            Samples::Sixteen(
                rgb.iter()
                    .flat_map(|p| [level(p[0]), level(p[1]), level(p[2]), u16::MAX])
                    .collect(),
            )
        };
        drop(rgb);
        if !dct && plan.reduces() {
            samples = match samples {
                Samples::Eight(v) => Samples::Eight(reduce::whole(&v, plan)?),
                Samples::Sixteen(v) => Samples::Sixteen(reduce::whole(&v, plan)?),
            };
        }
        Ok(Pixels {
            width: plan.out_width(),
            height: plan.out_height(),
            samples,
        })
    }
}

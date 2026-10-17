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

use crate::{ImageError, Pixels, Samples, check_size};
use arith::{Arith, Conditioning};
use color::Plane;
use huffman::{HuffmanState, Source};
use markers::{Frame, Process, Scan, Segment, Tables};

/// The decoded frame so far: each component's coefficients or samples.
struct Image {
    frame: Frame,
    hmax: usize,
    vmax: usize,
    /// For each component: its coefficient blocks (DCT) or its samples (lossless), its
    /// quantization table once a scan latches it, and its size in blocks or samples.
    parts: Vec<Part>,
}

struct Part {
    coefs: Vec<[i32; 64]>,
    samples: Vec<u16>,
    quant: Option<[u16; 64]>,
    /// The component's true width and height in samples.
    width: usize,
    height: usize,
    /// The blocks a non-interleaved scan covers, and the blocks stored (whole MCUs).
    blocks_w: usize,
    blocks_h: usize,
    stored_w: usize,
}

fn malformed(cause: impl Into<String>) -> ImageError {
    ImageError::Malformed(cause.into())
}

/// The pixels of a JPEG file whose coding process `zune-jpeg` does not decode.
///
/// # Errors
///
/// [`ImageError::Malformed`] for a file this decoder cannot read, [`ImageError::TooLarge`]
/// or [`ImageError::Empty`] for a frame past the budget or of no pixels.
pub(crate) fn decode(data: &[u8]) -> Result<Pixels, ImageError> {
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
                image = Some(Image::new(frame)?);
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
    fn new(frame: Frame) -> Result<Self, ImageError> {
        let (width, height) = (frame.width, frame.height);
        check_size(
            u32::try_from(width).unwrap_or(u32::MAX),
            u32::try_from(height).unwrap_or(u32::MAX),
        )?;
        let hmax = frame.components.iter().map(|c| c.h).max().unwrap_or(1);
        let vmax = frame.components.iter().map(|c| c.v).max().unwrap_or(1);
        let unit = match frame.process {
            Process::Dct { .. } => 8,
            Process::Lossless => 1,
        };
        let mcux = width.div_ceil(unit * hmax);
        let mcuy = height.div_ceil(unit * vmax);
        let parts = frame
            .components
            .iter()
            .map(|c| {
                let cw = (width * c.h).div_ceil(hmax);
                let ch = (height * c.v).div_ceil(vmax);
                let (stored_w, stored_h) = (mcux * c.h, mcuy * c.v);
                let dct = matches!(frame.process, Process::Dct { .. });
                Part {
                    coefs: if dct {
                        vec![[0; 64]; stored_w * stored_h]
                    } else {
                        Vec::new()
                    },
                    samples: if dct {
                        Vec::new()
                    } else {
                        vec![0; stored_w * stored_h]
                    },
                    quant: None,
                    width: cw,
                    height: ch,
                    blocks_w: cw.div_ceil(unit),
                    blocks_h: ch.div_ceil(unit),
                    stored_w,
                }
            })
            .collect();
        Ok(Self {
            frame,
            hmax,
            vmax,
            parts,
        })
    }

    /// Decodes `scan` (its data in `data`) into the parts; where the next marker stands.
    fn scan(&mut self, data: &[u8], scan: &Scan, tables: &Tables) -> Result<usize, String> {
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
        match self.frame.process {
            Process::Dct {
                progressive,
                arithmetic,
            } => {
                self.dct_scan(&mut src, scan, &comps, tables, progressive, arithmetic)?;
            }
            Process::Lossless => self.lossless_scan(&mut src, scan, &comps, tables)?,
        }
        Ok(src.end())
    }

    /// The blocks of a scan in coding order: the part and block index of each, MCU by MCU.
    fn blocks(&self, comps: &[(usize, usize, usize)]) -> Vec<Vec<(usize, usize, usize)>> {
        if let [(index, ..)] = comps {
            let part = &self.parts[*index];
            let mut mcus = Vec::with_capacity(part.blocks_w * part.blocks_h);
            for by in 0..part.blocks_h {
                for bx in 0..part.blocks_w {
                    mcus.push(vec![(0, *index, by * part.stored_w + bx)]);
                }
            }
            return mcus;
        }
        let unit = match self.frame.process {
            Process::Dct { .. } => 8,
            Process::Lossless => 1,
        };
        let mcux = self.frame.width.div_ceil(unit * self.hmax);
        let mcuy = self.frame.height.div_ceil(unit * self.vmax);
        let mut mcus = Vec::with_capacity(mcux * mcuy);
        for my in 0..mcuy {
            for mx in 0..mcux {
                let mut mcu = Vec::new();
                for (ci, &(index, ..)) in comps.iter().enumerate() {
                    let c = &self.frame.components[index];
                    let stored_w = self.parts[index].stored_w;
                    for by in 0..c.v {
                        for bx in 0..c.h {
                            mcu.push((ci, index, (my * c.v + by) * stored_w + mx * c.h + bx));
                        }
                    }
                }
                mcus.push(mcu);
            }
        }
        mcus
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
        let mut arith = Arith::new();
        arith.reset(&table_ids, clears_dc, clears_ac);
        let mut huff = HuffmanState::default();
        let mcus = self.blocks(comps);
        for (n, mcu) in mcus.iter().enumerate() {
            if tables.restart > 0 && n > 0 && n % tables.restart == 0 {
                src.restart();
                arith.reset(&table_ids, clears_dc, clears_ac);
                huff = HuffmanState::default();
            }
            for &(ci, index, block_at) in mcu {
                let (dc, ac) = table_ids[ci];
                let cond = Conditioning {
                    dc: tables.arith_dc[dc],
                    ac: tables.arith_ac[ac],
                };
                let block = &mut self.parts[index].coefs[block_at];
                if arithmetic {
                    match (progressive, ss, ah) {
                        (false, ..) => arith.sequential(src, ci, (dc, ac), cond, block)?,
                        (true, 0, 0) => arith.dc_first(src, ci, dc, cond, al, block)?,
                        (true, 0, _) => arith.dc_refine(src, al, block),
                        (true, _, 0) => arith.ac_first(src, ac, cond, band, block)?,
                        (true, _, _) => arith.ac_refine(src, ac, band, block)?,
                    }
                    continue;
                }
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
                            block,
                        )?;
                    }
                    (true, 0, 0) => {
                        huffman::dc_first(src, dc_table()?, &mut huff.dc_pred[ci], al, block)?
                    }
                    (true, 0, _) => huffman::dc_refine(src, al, block),
                    (true, _, 0) => huffman::ac_first(src, ac_table()?, &mut huff, band, block)?,
                    (true, _, _) => huffman::ac_refine(src, ac_table()?, &mut huff, band, block)?,
                }
            }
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
        let mcus = self.blocks(comps);
        let mut mcus_per_row = mcus.len();
        if let [(index, ..)] = comps {
            mcus_per_row = self.parts[*index].blocks_w;
        } else if self.hmax > 0 {
            mcus_per_row = self.frame.width.div_ceil(self.hmax);
        }
        for (n, mcu) in mcus.iter().enumerate() {
            if tables.restart > 0 && n > 0 && n % tables.restart == 0 {
                src.restart();
            }
            for &(ci, _, at) in mcu {
                let table = tables.dc[comps[ci].1]
                    .as_ref()
                    .ok_or_else(|| String::from("a missing lossless Huffman table"))?;
                diffs[ci][at] = huffman::difference(src, table)?;
            }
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

    /// The decoded parts as RGBA pixels.
    fn pixels(self, tables: &Tables) -> Result<Pixels, ImageError> {
        let precision = self.frame.precision;
        let (width, height) = (self.frame.width, self.frame.height);
        let mut planes = Vec::with_capacity(self.parts.len());
        for (part, c) in self.parts.iter().zip(&self.frame.components) {
            let plane = match self.frame.process {
                Process::Dct { .. } => {
                    let quant = part.quant.unwrap_or([1; 64]);
                    let stride = part.stored_w * 8;
                    let rows = part.coefs.len() / part.stored_w.max(1);
                    let mut samples = vec![0u16; stride * rows * 8];
                    for (i, block) in part.coefs.iter().enumerate() {
                        let (bx, by) = (i % part.stored_w, i / part.stored_w);
                        idct::idct(
                            block,
                            &quant,
                            precision,
                            &mut samples,
                            by * 8 * stride + bx * 8,
                            stride,
                        );
                    }
                    Plane {
                        width: part.width,
                        height: part.height,
                        stride,
                        samples,
                    }
                }
                Process::Lossless => Plane {
                    width: part.width,
                    height: part.height,
                    stride: part.stored_w,
                    samples: part.samples.clone(),
                },
            };
            let full = color::upsample(&plane, (self.hmax / c.h, self.vmax / c.v), width, height)
                .ok_or_else(|| malformed("sampling factors libjpeg does not upsample"))?;
            planes.push(full);
        }
        let ids: Vec<u8> = self.frame.components.iter().map(|c| c.id).collect();
        let space = color::space(&ids, tables.jfif, tables.adobe);
        let rgb = color::to_rgb(&planes, space, precision);
        let max = (1u32 << precision) - 1;
        let w = u32::try_from(width).map_err(|_| malformed("a frame too wide"))?;
        let h = u32::try_from(height).map_err(|_| malformed("a frame too tall"))?;
        let samples = if precision <= 8 {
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
        Ok(Pixels {
            width: w,
            height: h,
            samples,
        })
    }
}

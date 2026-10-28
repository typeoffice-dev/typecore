//! Work on the rows of a filter's plane split among threads.
//!
//! A filter's result never depends on how its rows are split: each row is
//! computed by the same arithmetic on whichever thread runs it. wasm32 has no
//! threads to split among, and a plane too small to repay starting them is
//! worked on the calling thread.

#[cfg(not(target_arch = "wasm32"))]
use std::sync::OnceLock;

use super::pool::{self, Kept};
use super::roi;

/// The fewest pixels a thread is given: below this, starting it costs more
/// than it saves.
#[cfg(not(target_arch = "wasm32"))]
const MIN_PIXELS_PER_THREAD: usize = 1 << 16;

/// The most threads one plane is split among, so that the viewer's drawing
/// threads, each of which may be filtering, do not multiply past the machine.
#[cfg(not(target_arch = "wasm32"))]
const MAX_THREADS: usize = 8;

/// `work(first, rows)` over consecutive chunks of whole rows of `px`, each row
/// `width` pixels, `first` being the chunk's first row; the chunks together
/// cover every row once.
pub(crate) fn row_chunks<T, F>(px: &mut [T], width: usize, work: F)
where
    T: Send,
    F: Fn(usize, &mut [T]) + Sync,
{
    if width == 0 || px.is_empty() {
        return;
    }
    let rows = px.len() / width;
    let threads = threads(px.len()).min(rows);
    if threads <= 1 {
        work(0, px);
        return;
    }
    let per = rows.div_ceil(threads);
    std::thread::scope(|scope| {
        let mut chunks = px.chunks_mut(per * width).enumerate();
        // The calling thread takes the first chunk itself.
        let own = chunks.next();
        for (i, chunk) in chunks {
            let work = &work;
            scope.spawn(move || work(i * per, chunk));
        }
        if let Some((_, chunk)) = own {
            work(0, chunk);
        }
    });
}

/// `work(k, item)` for every item of `items`, each standing for `pixels_each`
/// pixels of work; the items are split among threads as rows are.
pub(crate) fn each<T, F>(items: &mut [T], pixels_each: usize, work: F)
where
    T: Send,
    F: Fn(usize, &mut T) + Sync,
{
    if items.is_empty() {
        return;
    }
    let threads = threads(items.len().saturating_mul(pixels_each)).min(items.len());
    let per = items.len().div_ceil(threads);
    let run = |first: usize, chunk: &mut [T]| {
        for (k, item) in chunk.iter_mut().enumerate() {
            work(first + k, item);
        }
    };
    if threads <= 1 {
        run(0, items);
        return;
    }
    std::thread::scope(|scope| {
        let mut chunks = items.chunks_mut(per).enumerate();
        let own = chunks.next();
        for (i, chunk) in chunks {
            let run = &run;
            scope.spawn(move || run(i * per, chunk));
        }
        if let Some((_, chunk)) = own {
            run(0, chunk);
        }
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn threads(pixels: usize) -> usize {
    static CORES: OnceLock<usize> = OnceLock::new();
    let cores = *CORES.get_or_init(|| std::thread::available_parallelism().map_or(1, usize::from));
    cores
        .min(MAX_THREADS)
        .min(pixels / MIN_PIXELS_PER_THREAD)
        .max(1)
}

#[cfg(target_arch = "wasm32")]
fn threads(_pixels: usize) -> usize {
    1
}

/// A plane of `len` pixels, rows `width` pixels, pixel `i` being `f(i)`.
pub(crate) fn generate<T, F>(len: usize, width: usize, f: F) -> Vec<T>
where
    T: Copy + Default + Send,
    F: Fn(usize) -> T + Sync,
{
    let mut out = vec![T::default(); len];
    row_chunks(&mut out, width, |first, rows| {
        let start = first * width;
        for (k, o) in rows.iter_mut().enumerate() {
            *o = f(start + k);
        }
    });
    out
}

/// A plane of `len` pixels, rows `width` pixels, pixel `i` being `f(i)` within
/// the spans `spans` gives for each row of tiles; past them a pixel is any finite
/// value, as [`pool::take`] gives it.
pub(crate) fn generate_in<T, F>(
    len: usize,
    width: usize,
    spans: &[Vec<(usize, usize)>],
    f: F,
) -> Vec<T>
where
    T: Kept,
    F: Fn(usize) -> T + Sync,
{
    let mut out = pool::take(len);
    row_chunks(&mut out, width, |first, rows| {
        for (r, row) in rows.chunks_exact_mut(width).enumerate() {
            let y = first + r;
            for &(x0, x1) in &spans[y / roi::TILE] {
                for (x, o) in row[x0..x1].iter_mut().enumerate() {
                    *o = f(y * width + x0 + x);
                }
            }
        }
    });
    out
}

/// How many columns [`down_bands`] works down at once: a band's row of pixels
/// stays in cache however tall the plane is. A band is a column of tiles.
const BAND: usize = roi::TILE;

/// `work(line, bw)` on every run of `runs` (rows `y0..y1` of each band of
/// columns), `line` holding the band's rows from `reach` above the run to `reach`
/// below it, cut to the plane, `bw` pixels a row; the run's rows of what `work`
/// leaves in `line` replace the plane's.
///
/// The bands are split among threads and memory is read in order, without
/// transposing the plane; a column's arithmetic is whatever `work` does to it.
pub(crate) fn down_bands<T, F>(
    px: &mut [T],
    width: usize,
    height: usize,
    runs: &[Vec<(usize, usize)>],
    reach: usize,
    work: F,
) where
    T: Copy + Send + Sync,
    F: Fn(&mut Vec<T>, usize) + Sync,
{
    let mut bands: Vec<Vec<(usize, usize, Vec<T>)>> =
        (0..width.div_ceil(BAND)).map(|_| Vec::new()).collect();
    {
        let src: &[T] = px;
        each(&mut bands, BAND * height, |k, band| {
            let (c0, c1) = (k * BAND, ((k + 1) * BAND).min(width));
            let bw = c1 - c0;
            for &(y0, y1) in &runs[k] {
                let (s0, s1) = (y0.saturating_sub(reach), (y1 + reach).min(height));
                let mut line: Vec<T> = Vec::with_capacity(bw * (s1 - s0));
                for y in s0..s1 {
                    line.extend_from_slice(&src[y * width + c0..y * width + c1]);
                }
                work(&mut line, bw);
                line.drain(..(y0 - s0) * bw);
                line.truncate((y1 - y0) * bw);
                band.push((y0, y1, line));
            }
        });
    }
    row_chunks(px, width, |first, rows| {
        for (r, row) in rows.chunks_exact_mut(width).enumerate() {
            let y = first + r;
            for (k, band) in bands.iter().enumerate() {
                let (c0, c1) = (k * BAND, ((k + 1) * BAND).min(width));
                let bw = c1 - c0;
                for (y0, y1, line) in band {
                    if (*y0..*y1).contains(&y) {
                        row[c0..c1].copy_from_slice(&line[(y - y0) * bw..(y - y0 + 1) * bw]);
                    }
                }
            }
        }
    });
}

/// `f(pixel of a, pixel of b)` for every pair of pixels of `a` and `b`, which
/// are the same size, rows `width` pixels, in order.
pub(crate) fn zip_map<F>(a: &[[f32; 4]], b: &[[f32; 4]], width: usize, f: F) -> Vec<[f32; 4]>
where
    F: Fn(&[f32; 4], &[f32; 4]) -> [f32; 4] + Sync,
{
    generate(a.len().min(b.len()), width, |i| f(&a[i], &b[i]))
}

/// The side of the square tiles a transpose copies, so a tile's rows and
/// columns both stay in cache.
const TILE: usize = 32;

/// `px`, `width` by `height`, transposed into a plane `height` by `width`.
pub(crate) fn transpose(px: &[[f32; 4]], width: usize, height: usize) -> Vec<[f32; 4]> {
    let mut out = vec![[0.0f32; 4]; px.len()];
    // Row `x` of the result is column `x` of `px`.
    row_chunks(&mut out, height, |first, rows| {
        let count = rows.len() / height;
        for x0 in (0..count).step_by(TILE) {
            let x1 = (x0 + TILE).min(count);
            for y0 in (0..height).step_by(TILE) {
                let y1 = (y0 + TILE).min(height);
                for x in x0..x1 {
                    let column = first + x;
                    let dst = &mut rows[x * height..(x + 1) * height];
                    for y in y0..y1 {
                        dst[y] = px[y * width + column];
                    }
                }
            }
        }
    });
    out
}

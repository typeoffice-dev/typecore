//! The frames of an animated GIF, each composited on the logical screen as the frames before
//! it leave it (the disposal methods of GIF89a, section 23), with how long each shows and how
//! many times the animation runs. A still GIF (one frame) is not an animation.

use std::num::NonZeroU64;
use std::sync::Arc;

use gif::{ColorOutput, DecodeOptions, DisposalMethod, MemoryLimit, Repeat};

use crate::from_gif::Place;
use crate::{ImageError, MAX_PIXELS, check_size};

/// One frame of an animation: the whole screen's straight RGBA pixels and how long it shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GifFrame {
    pub pixels: Arc<[u8]>,
    /// In ms.
    pub delay: u32,
}

/// An animated GIF's frames.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GifAnimation {
    pub width: u32,
    pub height: u32,
    pub frames: Vec<GifFrame>,
    /// How many times the frames play (the NETSCAPE2.0 loop count, plus the first play);
    /// `None` without end. A GIF without the extension plays once.
    pub plays: Option<u32>,
}

/// The bytes a frame holds besides its pixels: the frame itself, its pixels' shared header and
/// the allocator's rounding. Counted in every budget, so a GIF of many tiny frames is bounded
/// by its frame count as much as by its pixels.
pub const FRAME_OVERHEAD: usize = 128;

/// The most frames an animation holds; a GIF with more is drawn still. PowerPoint's reader of a
/// multi-frame image keeps one delay per frame and states no limit, so this is the crate's own
/// resource bound: 4096 frames of 100 ms play for nearly seven minutes.
pub const MAX_FRAMES: usize = 4096;

impl GifAnimation {
    /// The bytes the animation holds: every frame's pixels and its [`FRAME_OVERHEAD`].
    #[must_use]
    pub fn held_bytes(&self) -> usize {
        let per_frame =
            (self.width as usize * self.height as usize * 4).saturating_add(FRAME_OVERHEAD);
        self.frames.len().saturating_mul(per_frame)
    }

    /// One run through the frames, in ms.
    #[must_use]
    pub fn run(&self) -> u64 {
        self.frames.iter().map(|f| u64::from(f.delay)).sum()
    }

    /// The frame shown `ms` after the animation started, and how long until the next one
    /// (`None` once the last play has ended on its last frame).
    #[must_use]
    pub fn at(&self, ms: u64) -> (usize, Option<u64>) {
        let run = self.run();
        if run == 0 || self.frames.is_empty() {
            return (0, None);
        }
        if let Some(plays) = self.plays
            && ms >= run * u64::from(plays)
        {
            return (self.frames.len() - 1, None);
        }
        let mut t = ms % run;
        for (i, frame) in self.frames.iter().enumerate() {
            let delay = u64::from(frame.delay);
            if t < delay {
                return (i, Some(delay - t));
            }
            t -= delay;
        }
        (self.frames.len() - 1, None)
    }
}

/// How long a frame stating no delay (0) shows for, in ms. PowerPoint 16.114 shows such a frame
/// for 100 ms and keeps every stated delay, 10 ms too (a movie export of GIFs of 0, 10, 20, 50 and
/// 100 ms frames, testing/powerpoint-probes/media). PowerPoint reads a frame's unclamped delay and,
/// when that is 0, the delay ImageIO clamps (0.1 s for a 0 delay).
pub const SHORT_DELAY: u32 = 100;

fn malformed(e: gif::DecodingError) -> ImageError {
    ImageError::Malformed(e.to_string())
}

fn options() -> DecodeOptions {
    let mut options = DecodeOptions::new();
    options.set_color_output(ColorOutput::RGBA);
    if let Some(limit) = NonZeroU64::new(MAX_PIXELS * 4) {
        options.set_memory_limit(MemoryLimit::Bytes(limit));
    }
    options
}

/// What reading the animation of the GIF `bytes` takes, in bytes: each frame's pixels and its
/// [`FRAME_OVERHEAD`], as the frames' headers state them, with no pixel of the file decoded. A
/// frame larger than the screen it is cut to counts by its own size. `None` for a still GIF and one
/// of more than [`MAX_FRAMES`] frames, which is drawn still.
///
/// # Errors
///
/// [`ImageError::Malformed`] when the headers do not read, [`ImageError::TooLarge`] for a screen
/// or a frame past the pixel budget.
pub fn gif_animation_size(bytes: &[u8]) -> Result<Option<usize>, ImageError> {
    let mut options = options();
    options.skip_frame_decoding(true);
    let mut decoder = options.read_info(bytes).map_err(malformed)?;
    let (width, height) = (u32::from(decoder.width()), u32::from(decoder.height()));
    check_size(width, height)?;
    let screen = width as usize * height as usize * 4;
    let (mut frames, mut takes) = (0, 0usize);
    while let Some(frame) = decoder.next_frame_info().map_err(malformed)? {
        let place = Place::of(frame);
        place.check(MAX_PIXELS)?;
        frames += 1;
        if frames > MAX_FRAMES {
            return Ok(None);
        }
        takes = takes
            .saturating_add(screen.max(place.width * place.height * 4))
            .saturating_add(FRAME_OVERHEAD);
    }
    Ok((frames > 1).then_some(takes))
}

/// The animation of the GIF `bytes`; `None` for one that is drawn still: a GIF
/// [`gif_animation_size`] gives no size for, and one that takes more than `budget` bytes. No pixel
/// of such a file is decoded.
///
/// # Errors
///
/// [`ImageError::Malformed`] when the file does not read, [`ImageError::TooLarge`] for a screen
/// or a frame past the pixel budget.
pub fn gif_animation(bytes: &[u8], budget: usize) -> Result<Option<GifAnimation>, ImageError> {
    if gif_animation_size(bytes)?.is_none_or(|takes| takes > budget) {
        return Ok(None);
    }
    let mut decoder = options().read_info(bytes).map_err(malformed)?;
    let (width, height) = (u32::from(decoder.width()), u32::from(decoder.height()));
    check_size(width, height)?;
    let stride = width as usize * 4;
    let size = stride * height as usize;
    let mut canvas = vec![0u8; size];
    let mut frames: Vec<GifFrame> = Vec::new();
    let mut pixels: Vec<u8> = Vec::new();
    while let Some(frame) = decoder.next_frame_info().map_err(malformed)? {
        let place = Place::of(frame);
        let (stated_delay, dispose) = (frame.delay, frame.dispose);
        place.check(MAX_PIXELS)?;
        let frame_size = place.width * place.height * 4;
        // Emptied first: an index past the palette leaves its pixel as it is.
        pixels.clear();
        pixels.resize(frame_size, 0);
        decoder.read_into_buffer(&mut pixels).map_err(malformed)?;
        let (left, top) = (place.left, place.top);
        let (fw, fh) = (place.width, place.height);
        let before = (dispose == DisposalMethod::Previous).then(|| canvas.clone());
        let frame_stride = fw * 4;
        for (row, line) in pixels.chunks_exact(frame_stride.max(1)).enumerate() {
            let y = top + row;
            if y >= height as usize || left >= width as usize {
                continue;
            }
            let kept = frame_stride.min(stride - left * 4);
            let at = y * stride + left * 4;
            // A transparent pixel of the frame leaves what is beneath.
            let (dst, _) = canvas[at..at + kept].as_chunks_mut::<4>();
            let (src, _) = line[..kept].as_chunks::<4>();
            for (dst, src) in dst.iter_mut().zip(src) {
                if src[3] != 0 {
                    *dst = *src;
                }
            }
        }
        let delay = u32::from(stated_delay) * 10;
        frames.push(GifFrame {
            pixels: Arc::from(canvas.as_slice()),
            delay: if delay == 0 { SHORT_DELAY } else { delay },
        });
        match dispose {
            DisposalMethod::Background => {
                for y in top..(top + fh).min(height as usize) {
                    if left >= width as usize {
                        break;
                    }
                    let end = (left + fw).min(width as usize);
                    canvas[y * stride + left * 4..y * stride + end * 4].fill(0);
                }
            }
            DisposalMethod::Previous => {
                if let Some(before) = before {
                    canvas = before;
                }
            }
            DisposalMethod::Any | DisposalMethod::Keep => {}
        }
    }
    let plays = match decoder.repeat() {
        Repeat::Infinite => None,
        Repeat::Finite(n) => Some(u32::from(n) + 1),
    };
    Ok(Some(GifAnimation {
        width,
        height,
        frames,
        plays,
    }))
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use super::*;

    /// A 2 by 1 GIF of `frames`, each `(left, colour index, delay in 1/100 s, disposal)` drawing
    /// one pixel, looping `repeat`.
    fn gif(frames: &[(u16, u8, u16, DisposalMethod)], repeat: Option<Repeat>) -> Vec<u8> {
        let palette = [0, 0, 0, 255, 0, 0, 0, 255, 0];
        let mut out = Vec::new();
        {
            let mut encoder = gif::Encoder::new(&mut out, 2, 1, &palette).expect("a header");
            if let Some(repeat) = repeat {
                encoder.set_repeat(repeat).expect("the loop extension");
            }
            for &(left, index, delay, dispose) in frames {
                let mut frame = gif::Frame {
                    left,
                    top: 0,
                    width: 1,
                    height: 1,
                    delay,
                    dispose,
                    buffer: Cow::Owned(vec![index]),
                    ..gif::Frame::default()
                };
                frame.transparent = None;
                encoder.write_frame(&frame).expect("a frame");
            }
        }
        out
    }

    #[test]
    fn a_still_gif_is_no_animation() {
        let still = gif(&[(0, 1, 0, DisposalMethod::Keep)], None);
        assert_eq!(gif_animation(&still, usize::MAX), Ok(None));
    }

    #[test]
    fn frames_are_composited_and_disposed_and_timed() {
        let bytes = gif(
            &[
                (0, 1, 20, DisposalMethod::Keep),
                (1, 2, 0, DisposalMethod::Background),
                (1, 1, 1, DisposalMethod::Keep),
            ],
            Some(Repeat::Finite(1)),
        );
        let animation = gif_animation(&bytes, usize::MAX)
            .expect("reads")
            .expect("animated");
        assert_eq!(animation.frames.len(), 3);
        let px = |f: usize| animation.frames[f].pixels.to_vec();
        assert_eq!(px(0), vec![255, 0, 0, 255, 0, 0, 0, 0]);
        assert_eq!(
            px(1),
            vec![255, 0, 0, 255, 0, 255, 0, 255],
            "the first frame is kept"
        );
        assert_eq!(
            px(2),
            vec![255, 0, 0, 255, 255, 0, 0, 255],
            "the second frame's area was cleared, then drawn again"
        );
        let delays: Vec<u32> = animation.frames.iter().map(|f| f.delay).collect();
        assert_eq!(
            delays,
            vec![200, SHORT_DELAY, 10],
            "no delay shows 100 ms, 10 ms is kept"
        );
        assert_eq!(animation.plays, Some(2));
        assert_eq!(animation.run(), 310);
        assert_eq!(animation.at(0), (0, Some(200)));
        assert_eq!(animation.at(250), (1, Some(50)));
        assert_eq!(animation.at(360), (0, Some(150)), "the second play");
        assert_eq!(animation.at(700), (2, None), "rests on the last frame");
    }

    #[test]
    fn an_animation_past_its_budget_is_drawn_still() {
        let bytes = gif(
            &[
                (0, 1, 20, DisposalMethod::Keep),
                (1, 2, 20, DisposalMethod::Keep),
            ],
            Some(Repeat::Infinite),
        );
        // Two frames of 8 bytes of pixels each, and each frame's overhead.
        let fits = 2 * (8 + FRAME_OVERHEAD);
        assert_eq!(gif_animation(&bytes, fits - 1), Ok(None));
        let animation = gif_animation(&bytes, fits)
            .expect("reads")
            .expect("animated");
        assert_eq!(animation.held_bytes(), fits);
        assert_eq!(animation.plays, None);
        assert!(animation.at(10_000_000).1.is_some(), "plays without end");
    }

    /// What a file takes is known from its headers alone: one whose pixels do not decode is told
    /// before one is read.
    #[test]
    fn what_a_gif_takes_is_read_from_its_headers() {
        let frame = (0, 1, 20, DisposalMethod::Keep);
        let bytes = gif(&[frame, frame, frame], Some(Repeat::Infinite));
        let takes = 3 * (8 + FRAME_OVERHEAD);
        assert_eq!(gif_animation_size(&bytes), Ok(Some(takes)));
        assert_eq!(gif_animation_size(&gif(&[frame], None)), Ok(None));
        // The last frame's pixels begin with a code no table holds: ten bytes of the frame's
        // descriptor, the code size and the length of the block stand before them.
        let mut broken = bytes.clone();
        let descriptor = broken.iter().rposition(|b| *b == 0x2C).expect("a frame");
        broken[descriptor + 12] = 0xFF;
        assert_eq!(gif_animation_size(&broken), Ok(Some(takes)));
        assert!(gif_animation(&broken, takes).is_err());
        assert_eq!(gif_animation(&broken, takes - 1), Ok(None));
    }

    /// A crafted file of tiny frames: its pixels fit any budget, but its frames' own bytes and
    /// their count do not.
    #[test]
    fn a_gif_of_many_tiny_frames_is_bounded_by_its_frames_and_drawn_still() {
        let frames: Vec<(u16, u8, u16, DisposalMethod)> = (0..MAX_FRAMES + 1)
            .map(|i| (0, 1 + (i % 2) as u8, 1, DisposalMethod::Keep))
            .collect();
        let bytes = gif(&frames, Some(Repeat::Infinite));
        assert_eq!(
            gif_animation(&bytes, usize::MAX),
            Ok(None),
            "past the frame cap"
        );
        // Under the cap, the frames' overhead counts against the budget: pixels alone (8 bytes a
        // frame) would fit in a ninth of it.
        let some = gif(&frames[..1000], Some(Repeat::Infinite));
        assert_eq!(gif_animation(&some, 1000 * 8 * 9), Ok(None));
        let held = gif_animation(&some, usize::MAX)
            .expect("reads")
            .expect("animated")
            .held_bytes();
        assert_eq!(held, 1000 * (8 + FRAME_OVERHEAD));
    }
}

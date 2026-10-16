# EMF pen width probe

Settles the width PowerPoint strokes an EMF picture's pens at, and the box it lays the metafile's
frame on: each deck holds one metafile a slide, each metafile strokes horizontal lines, each with a
pen of its own width, and the picture is placed at 0.5, 1 and 1.8 times its frame's size.

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/<work-dir>
```

`make_decks.py` writes the decks over the masters of `testing/fixtures/vector-metafile.pptx` as commit
`f2cc0b84deaabf1144b6834ca70392c7f9a88b5e` holds it (`FIXTURES_COMMIT`)
(`../probe_deck.py`); `run.sh` has PowerPoint draw them through `testing/reference render`, and
`read.py` (PyMuPDF and Pillow) writes `readings.json`: for every slide the pens' widths in logical
units, the stroked lines PowerPoint wrote to its PDF top to bottom (`y_pt`, the line's place on
the page, and `width_pt`, its width in the content's own units, which are the metafile's logical
units) and the dark rows of the PNG down the picture's middle.

| Variable | Values |
| --- | --- |
| Mapping mode | `MM_TEXT`, `MM_LOMETRIC`, `MM_HIMETRIC`, `MM_TWIPS`, `MM_ANISOTROPIC` with the window twice and half the viewport, `MM_ISOTROPIC` with the window half the viewport, `MM_TEXT` on a 300 dpi reference device |
| Pen | `EMR_CREATEPEN` (`pen`), `EMR_EXTCREATEPEN` with `PS_GEOMETRIC` (`geometric`) and with `PS_COSMETIC` (`cosmetic`) |
| Pen width | 0, 1 and 3 logical units, and the widths that make 2, 6, 12 and 24 pixels of the reference device |
| Picture scale | 0.5, 1 and 1.8 times the frame |

## Results

PowerPoint 16.113.4 (build 16.113.26100421), macOS 26.1, PNGs by pdftocairo 25.12.0; PowerPoint
drew this probe and `../math-wrap` in one session of 173 s, the reference tool's build included.

- **Hairlines**: every `EMR_CREATEPEN` pen, whatever its width (24 pixels included), every
  cosmetic pen and every pen of width 0 is stroked 0.240 to 0.241 pt wide on the page (1/300 inch)
  in every mapping mode and at every picture scale; the PNG shows one row.
- **Geometric pens**: a geometric pen of a width above 0 is stroked at its width in logical units
  through the mapping mode and the picture's scale, unrounded: 3 units of `MM_TEXT` at scale 1 are
  3 px, at 0.5 1.5 px; 3 units under a window twice the viewport are 1.5 px at scale 1.
- **The frame's box**: the frame (`rclFrame`) in device pixels is its millimetres times the
  header's pixels per millimetre (`szlDevice` over `szlMillimeters`), and the device rectangle
  laid on the picture's box reaches one pixel past its right and bottom edges: the probe's frame
  of 501.1 x 301.4 device pixels fills the picture as 502.1 x 302.44.
- **Metric mapping modes**: PowerPoint places the lines of `MM_LOMETRIC`, `MM_HIMETRIC` and
  `MM_TWIPS` metafiles on the picture as the reference device's millimetres give them.

`readings.json` holds every reading. `vendor/emf-core` strokes the pens by the first two results,
`slideglance-emf` (`src/frame.rs`) maps the frame by the third, and
`crates/slideglance-image/tests/emf_pen.rs` compares every line of the `MM_TEXT`, `MM_ISOTROPIC`
and `MM_ANISOTROPIC` metafiles with these readings. `emf-core` does not map the metric modes: their
lines fall outside the picture.

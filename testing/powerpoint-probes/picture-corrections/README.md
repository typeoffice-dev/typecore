# Picture corrections probe

Settles what PowerPoint for macOS writes and draws for a picture's corrections (그림 서식 › 그림 ›
그림 수정 and 그림 색: 선명도, 밝기, 대비, 채도, 온도), stated on the blip as
`a14:imgProps/a14:imgLayer` under the extension `{BEBA8EAE-BF5A-486C-A8C5-ECC9F3942E4B}`: the
layer is the original picture, each `a14:imgEffect` one correction, and the blip itself the
corrected picture.

```bash
./run.sh <out-dir> [<HD Photo file>] [<deck>...]
python3 -I drive.py <deck dir> <shot dir> <tools dir> <deck>...
python3 -I reset.py <deck dir> <shot dir> <tools dir>
```

`make_decks.py` writes the decks: one 256 by 192 px test picture per slide (gray, red, green and
blue ramps, a mixed ramp, a palette, a white and a black impulse on gray 128, an edge from 64 to
192, and hue ramps at full and half saturation), drawn at 256 by 192 pt. `run.sh` has PowerPoint
open each `pc-open-*` deck, save it as PDF and as a PPTX copy, one deck per hold of the PowerPoint
lock; the PDF's pictures are read with `pdfimages`. `drive.py` sets corrections on screen through
the shape-editing probe's driver: per slide of a `pc-*` screen deck it selects the picture, opens
그림 서식 › 서식 창 › 그림, sets the rows the deck's plan (`<deck>.json`) names through accessibility
(the `set` command of `../shape-editing/ax.swift`) and saves one copy `<deck>-set.pptx`. Tools:
build `ax`, `mouse` and `ppt-windows` as `../shape-editing/README.md` says.

| Deck | What it states |
| --- | --- |
| `pc-open-hd-png` | blip the test picture, layer a checkerboard PNG under the hdphoto relationship, brightness +40 % |
| `pc-open-img-png` | the same with the layer under the image relationship (PowerPoint repairs it; left out of the default run) |
| `pc-open-hd-jpg` | the same with the layer a JPEG |
| `pc-open-hd-wdp` | the same with the layer the HD Photo file named on the command line |
| `pc-open-self` | blip and layer the test picture, one part, brightness +40 % |
| `pc-bright`, `pc-contrast`, `pc-sat`, `pc-sharpen`, `pc-temp` | one value of one row per slide, set on screen |
| `pc-pairs` | several rows set in turn on one picture |
| `pc-source` | blip the test picture, layer the test picture mirrored, brightness set on screen |
| `pc-reread` | corrections stated with the layer the same part as the blip, read in the pane |
| `pc-kinds` | a JPEG picture, a picture with alpha, a picture four times larger drawn at the same size, the test picture drawn twice as large, temperatures 4700 K and 1500 K |
| `pc-alpha` | the test picture with an alpha that does not follow its colour (`mixed_alpha_pixel`, every level on each row), under 온도 4700 K (set twice) and 8800 K, 선명도 50 % and -50 %, 밝기 -40 % and 40 %, 대비 40 % and -40 %, 채도 50 % and 300 %, 온도 8800 K with 밝기 40 %, 선명도 50 % with 대비 -40 % |
| `pc-soften`, `pc-soften-tall` | 선명도 -50 % on grey fields (a white 4 by 4 block, a step from 64 to 192) of 256x192, 512x128, 128x512, 400x300, 512x512 and 192x256 pixels; the tall fields are drawn 400 pt tall so the driver can click them (each plan row gives the picture's centre) |
| `pc-reset` | per slide one picture drawn 300 by 150 pt with 선명도 25 %, 밝기 and 대비 20 %, 채도 150 %, 온도 7200 K, 회색조, 투명도 30 %, a layer of its own (the test picture mirrored) and an outer shadow; `reset.py` presses the pane's two 원래대로 and the ribbon's 그림 원래대로 and 그림 및 크기 원래대로, one a slide, and on the slides the plan marks `drag` holds 밝기's slider, drags it, posts Escape (`drag` only) and lets go |

## Results

PowerPoint 16.114 for Mac, macOS 26.6, 2026-11-18.

- **Opening and saving apply nothing.** A deck that states corrections over a blip that is not
  corrected opens without repair and draws the blip as it is (`pc-open-*`, the PDF's picture is
  the blip within one level); saving keeps the blip's bytes. PowerPoint computes the corrected
  picture only when a row changes on screen.
- **The corrected picture is computed from the layer.** `pc-source`: the picture written after
  밝기 20 % is the mirrored layer brightened, not the blip.
- **The layer may be a PNG or a JPEG of its own** under the hdphoto relationship
  (`http://schemas.microsoft.com/office/2007/relationships/hdphoto`): it opens, is kept byte for
  byte (renamed `hdphotoN.png`), is computed from, and the pane shows the corrections stated with
  it. Under the image relationship the deck is repaired. When the layer and the blip are one part
  (`pc-reread`, `pc-open-self`), the pane shows no correction and a row set on screen drops the
  stated ones.
- **What PowerPoint writes.** A picture without a layer that gets a correction gets its original as
  an HD Photo layer (`hdphotoN.wdp`, a PNG or JPEG original alike) and its corrected picture as an
  RGBA PNG at the layer's pixel size (1024 by 768 stays 1024 by 768), whatever the original's
  format. The elements are written in one order whatever order the rows were set in:
  `sharpenSoften`, `colorTemperature`, `saturation`, `brightnessContrast` (`bright` before
  `contrast` in one element); a row at its neutral value is not written. Setting 밝기 then 대비 and
  대비 then 밝기 give the same picture, byte for byte.
- **밝기** changes each channel in linear light (sRGB transfer), by the gain (1 + b)^2.2 below 0 and
  (1 − b)^−2.2 above 0, within one level of every sample of `pc-bright`.
- **채도** up to 100 % mixes each pixel in linear light toward the unweighted mean of its red, green
  and blue (pure red, green and blue all become 156 at 0 %), within one level. Above 100 % the
  change depends on the pixel: a saturated colour barely moves, a pale one more.
- **대비** is an S curve through 128 that keeps 0 and 255 up to −40 %; it maps alpha too: at −80 %
  every pixel's alpha becomes 158 (an alpha ramp 255..0 becomes 158..97), and PowerPoint draws the
  picture that transparent.
- **선명도** sharpens with a profile fixed in pixels (the same on the picture four times larger) and
  softens with a blur whose reach grows with the picture's size; the drawn size changes nothing.
- **A partly transparent pixel** (`pc-alpha`, `pc-kinds`) is written as its corrected colour
  multiplied by its alpha, rounded to a whole level and divided by that alpha again: compared on
  the colour multiplied by alpha, brightness, saturation, temperature and the pairs are within
  one level of every pixel, contrast and softening within two or three. Every correction but two
  works on the straight colour: temperature starts from the colour multiplied by alpha, and
  sharpening keeps alpha and moves the straight colour away from the blur of the neighbourhood,
  each neighbour weighed by its alpha (within one level on all but 15 of 49,152 pixels); softening
  blurs the colour multiplied by alpha, and alpha with it. A fully transparent pixel keeps no
  colour: under 대비 -80 %, which gives it alpha 97, it is written black.
- **온도** scales each channel in linear light, green about 1: 11200 K (1.234, 1, 0.722), 8800 K
  (1.122, 1, 0.870), 7200 K (1.034, 1, 0.967), 5900 K (0.983, 1, 1.141), 5300 K (0.95, 1.02, 1.31),
  white clipped.
- Through accessibility the 온도 field takes a value only on its second setting in a session.
- **What each 원래대로 takes off** (`pc-reset`, the pane read before and after, the saved copy):
  그림 수정's takes off `sharpenSoften` and `brightnessContrast` and keeps 온도, 채도, 회색조,
  투명도 (`alphaModFix`), the shadow and the size. 그림 색's takes off `colorTemperature`,
  `saturation` and the recolouring (`grayscl`) and keeps 선명도, 밝기, 대비, 투명도, the shadow and
  the size. The ribbon's 그림 원래대로 makes the picture its layer (the blip is the layer's pixels,
  the extension and its layer relationship gone), takes off the recolouring, `alphaModFix` and the
  effects (`effectLst`), and keeps the size (3810000 by 1905000 EMU). 그림 및 크기 원래대로 does the
  same and sets the size to the picture's own (1625600 by 1219200 EMU for 256 by 192 px, 144 px an
  inch).
- **Escape while a correction slider is held cancels nothing.** 밝기 dragged from 20 % to 77 % and
  Escape posted with the button down: the row shows 77 %, letting go keeps it, and the saved copy
  states `bright="77000"`. After the Escape PowerPoint stays in the slider's tracking when the
  button is let go, until the next click.

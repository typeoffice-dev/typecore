#!/bin/bash
# Writes the JPEG fixtures of crates/slideglance-image/src/jpeg/tests.rs with libjpeg-turbo 3's
# cjpeg (3.2.0 wrote the committed files) from the 64 by 64 source picture the tests describe:
# red 4x, green 4y, blue 255 on the 16 px squares where x / 16 + y / 16 is odd and 64 elsewhere.
# Usage: ./make.sh (from this folder)
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
tmp="$(mktemp -d)"
python3 -I - "$tmp/source.ppm" <<'PY'
import sys
w = h = 64
rows = bytearray()
for y in range(h):
    for x in range(w):
        blue = 255 if (x // 16 + y // 16) % 2 else 64
        rows += bytes((4 * x, 4 * y, blue))
open(sys.argv[1], "wb").write(b"P6\n64 64\n255\n" + bytes(rows))
PY
make() {
  name="$1"; shift
  cjpeg "$@" "$tmp/source.ppm" > "$here/$name.jpg"
}
make baseline
make progressive -progressive
make arithmetic -arithmetic
make progressive-arithmetic -arithmetic -progressive
make arithmetic-restart -arithmetic -restart 1
make baseline-restart -restart 1
make sample2x1 -sample 2x1
make sample1x1 -sample 1x1
make grey-arithmetic -grayscale -arithmetic
make precision12 -precision 12
make precision12-progressive -precision 12 -progressive
make precision12-arithmetic -precision 12 -arithmetic
make lossless -lossless 1
make lossless-predictor4 -lossless 4
make lossless-transform2 -lossless 1,2
make lossless-restart -lossless 7 -restart 2
make lossless12 -precision 12 -lossless 1
make lossless16 -precision 16 -lossless 5
rm -rf "$tmp"

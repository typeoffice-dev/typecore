#!/bin/bash
# Writes the reduced decodes of crates/slideglance-image/src/reduce_tests.rs with libjpeg-turbo 3's
# djpeg (3.2.0 wrote the committed files): each fixture `make.sh` writes, decoded at a half, a
# quarter and an eighth of its size by the accurate integer inverse DCT, as PPM.
# Usage: ./scaled.sh (from this folder)
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
mkdir -p "$here/scaled"
for name in baseline progressive arithmetic progressive-arithmetic baseline-restart \
  sample2x1 sample1x1 grey-arithmetic precision12 precision12-progressive; do
  for scale in 2 4 8; do
    JSIMD_FORCENONE=1 djpeg -dct int -scale "1/$scale" -pnm "$here/$name.jpg" \
      > "$here/scaled/$name-$scale.pnm"
  done
done

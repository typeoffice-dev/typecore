#!/usr/bin/env bash
# Regenerates fonts/coverage.lock from the fetched app font set: for each file the chain ends in,
# the code point pages its character map maps, keyed by the file's SHA-256 in fonts/fonts.lock.
# Run it after scripts/fetch-fonts.py whenever a last-resort file of fonts/fonts.lock changes;
# the lazy_faces test of slideglance-font fails until the two agree.
set -euo pipefail
cd "$(dirname "$0")/.."
fonts=${SLIDEGLANCE_FONTS:-target/fonts}
out=$(mktemp)
trap 'rm -f -- "${out:?}"' EXIT
cargo run -q -p slideglance-font --example font_coverage -- "$fonts" > "$out"
cp -- "$out" fonts/coverage.lock

#!/bin/bash
# Usage: ./run.sh <work-dir> [<deck>...]. <work-dir> is inside PowerPoint's container
# (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/...). Writes the decks, has PowerPoint
# draw the named decks (all when none is named) through testing/reference render, which takes the
# PowerPoint lock itself (do not wrap this in lockf), and reads the result into readings.json.
# `$REFERENCE` names a built reference binary to use instead of `cargo run`.
set -u
dir="$1"
shift
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../../.." && pwd)"
mkdir -p "$dir/decks"
python3 -I "$here/make_decks.py" "$dir/decks" || exit 1
decks=()
if [ $# -eq 0 ]; then decks=("$dir"/decks/*.pptx); else for n in "$@"; do decks+=("$dir/decks/$n.pptx"); done; fi
start=$(date +%s)
for deck in "${decks[@]}"; do
  if [ -n "${REFERENCE:-}" ]; then
    "$REFERENCE" render "$deck" --out "$dir/out" --repo-root "$dir/decks" || exit 1
  else
    cargo run -q --manifest-path "$repo/testing/reference/Cargo.toml" -- render "$deck" \
      --out "$dir/out" --repo-root "$dir/decks" || exit 1
  fi
done
echo "axis-readings: $(( $(date +%s) - start )) s in PowerPoint"
# PyMuPDF is the only dependency of read.py; `uv run --with pymupdf` supplies it where it is not installed.
python3 -I "$here/read.py" "$dir/decks" "$dir/out" "$here/readings.json" 2>/dev/null \
  || uv run --offline --no-project --with pymupdf python -I "$here/read.py" "$dir/decks" "$dir/out" "$here/readings.json"

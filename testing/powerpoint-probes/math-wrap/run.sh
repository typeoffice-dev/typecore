#!/bin/bash
# Usage: ./run.sh <work-dir>. <work-dir> is inside PowerPoint's container
# (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/...). Writes the decks, has
# PowerPoint draw them through testing/reference render (which takes the PowerPoint lock
# itself; do not wrap this in lockf) and reads the result into readings.json.
set -u
dir="$1"
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../../.." && pwd)"
mkdir -p "$dir/decks"
python3 -I "$here/make_decks.py" "$dir/decks" || exit 1
start=$(date +%s)
cargo run -q --manifest-path "$repo/testing/reference/Cargo.toml" -- render "$dir"/decks/*.pptx \
  --out "$dir/out" --repo-root "$dir/decks" || exit 1
echo "math-wrap: $(( $(date +%s) - start )) s in PowerPoint"
python3 -I "$here/read.py" "$dir/decks/manifest.json" "$dir/out" "$here/readings.json"

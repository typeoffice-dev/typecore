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
# One deck per call, so the PowerPoint lock is held for one deck at a time.
for deck in "$dir"/decks/*.pptx; do
  start=$(date +%s)
  cargo run -q --manifest-path "$repo/testing/reference/Cargo.toml" -- render "$deck" \
    --out "$dir/out" --repo-root "$dir/decks" || exit 1
  echo "east-asian-slot: $(basename "$deck") $(( $(date +%s) - start )) s in PowerPoint"
done
python3 -I "$here/read.py" "$dir/decks" "$dir/out" "$here/readings.json"

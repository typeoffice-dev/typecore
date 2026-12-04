#!/bin/bash
# Usage: ./run.sh <work-dir> [<deck>...] and ./run.sh --save <work-dir> <deck>...
# <work-dir> is inside PowerPoint's container (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/...).
# Writes the decks, has PowerPoint draw the named decks (every deck when none is named) through
# testing/reference render, which takes the PowerPoint lock itself, one deck per hold (do not wrap
# this in lockf), and reads the result into readings.json. `$REFERENCE` names a built reference
# binary to use instead of `cargo run`. With --save, PowerPoint opens each named deck and saves a
# copy into <work-dir>/saved under the PowerPoint lock instead (a save still running after 120 s
# is stopped and its dialog cancelled; the deck is closed on every way out, ../lib/powerpoint.sh).
set -u
save=0
if [ "${1:-}" = "--save" ]; then save=1; shift; fi
dir="$1"
shift
here="$(cd "$(dirname "$0")" && pwd)"
. "$here/../lib/powerpoint.sh"
repo="$(cd "$here/../../.." && pwd)"
mkdir -p "$dir/decks" "$dir/saved"
python3 -I "$here/make_decks.py" "$dir/decks" || exit 1
decks=()
if [ $# -eq 0 ]; then
  decks=("$dir"/decks/*.pptx)
else
  for name in "$@"; do decks+=("$dir/decks/$name.pptx"); done
fi
start=$(date +%s)
for deck in "${decks[@]}"; do
  name="$(basename "$deck")"
  if [ $save -eq 1 ]; then
    typeslides_ppt_locked /bin/bash -c '
      . "$TYPESLIDES_PPT_LIB/powerpoint.sh"
      typeslides_ppt_lock
      typeslides_ppt_launch
      typeslides_ppt_refuse_if_blocked "$4" || exit 3
      typeslides_ppt_watch "$4"
      TYPESLIDES_PPT_PENDING_OUTPUT="$3/saved/$4" typeslides_ppt_osascript 120 "$3/$4.out" \
        "$1/../smartart-drawing/save_copy.applescript" "$2" "$3/saved/$4" "$4" "$4"
      if [ $? -eq 124 ]; then echo "TIMEOUT on $4: $(osascript "$1/../cancel-dialog.applescript" "$4")"
      fi
      typeslides_ppt_close_left || exit 4
    ' _ "$here" "$deck" "$dir" "$name"
  elif [ -n "${REFERENCE:-}" ]; then
    "$REFERENCE" render "$deck" --out "$dir/out" --repo-root "$dir/decks" || echo "undrawn-parts: $name failed"
  else
    cargo run -q --manifest-path "$repo/testing/reference/Cargo.toml" -- render "$deck" \
      --out "$dir/out" --repo-root "$dir/decks" || echo "undrawn-parts: $name failed"
  fi
done
echo "undrawn-parts: $(( $(date +%s) - start )) s in PowerPoint"
[ $save -eq 1 ] && exit 0
python3 -I "$here/read.py" "$dir/decks" "$dir/out" "$here/readings.json"

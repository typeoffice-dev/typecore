#!/bin/bash
# Usage: ./run.sh <work-dir>. <work-dir> is inside PowerPoint's container
# (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/...). Writes the deck, has PowerPoint
# read its words under the PowerPoint lock (a read still running after 120 s is stopped, its
# dialog cancelled and the deck closed by name), then writes readings.json.
set -u
dir="$1"
here="$(cd "$(dirname "$0")" && pwd)"
. "$here/../lib/powerpoint.sh"
mkdir -p "$dir"
python3 -I "$here/make_deck.py" "$dir/word-boundaries.pptx" "$dir/cases.json" || exit 1
start=$(date +%s)
typeslides_ppt_locked /bin/bash -c '
  here="$1"; dir="$2"
  . "$TYPESLIDES_PPT_LIB/powerpoint.sh"
  typeslides_ppt_lock
  typeslides_ppt_launch
  typeslides_ppt_refuse_if_blocked word-boundaries.pptx || exit 3
  typeslides_ppt_watch word-boundaries.pptx
  osascript "$here/read_words.applescript" "$dir/word-boundaries.pptx" word-boundaries.pptx \
    > "$dir/raw.txt" 2> "$dir/error.txt" &
  pid=$!
  for i in $(seq 1 120); do
    kill -0 $pid 2>/dev/null || break
    sleep 1
  done
  if kill -0 $pid 2>/dev/null; then
    kill $pid
    typeslides_ppt_pending
    echo "TIMEOUT: $(osascript "$here/../cancel-dialog.applescript" word-boundaries.pptx)"
  fi
  wait $pid 2>/dev/null
  status=$?
  grep -q -e -1712 "$dir/error.txt" && typeslides_ppt_pending
  if [ $status -ne 0 ]; then
    echo "read failed ($status): $(cat "$dir/error.txt")"
    osascript "$here/../cancel-dialog.applescript" word-boundaries.pptx >/dev/null 2>&1
  fi
  typeslides_ppt_close_left || echo "STUCK: a window of word-boundaries.pptx is still open in PowerPoint"
' _ "$here" "$dir"
echo "word-boundaries: $(( $(date +%s) - start )) s with the lock"
[ -s "$dir/raw.txt" ] || { echo "no readings"; exit 1; }
python3 -I "$here/read.py" "$dir/cases.json" "$dir/raw.txt" "$here/readings.json"

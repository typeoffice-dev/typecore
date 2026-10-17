#!/bin/bash
# Usage: ./run.sh <work-dir>. <work-dir> is inside PowerPoint's container
# (~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/...). Writes the deck, has PowerPoint
# read its words under the PowerPoint lock (a read still running after 120 s is stopped, its
# dialog cancelled and the deck closed by name), then writes readings.json.
set -u
dir="$1"
here="$(cd "$(dirname "$0")" && pwd)"
mkdir -p "$dir"
python3 -I "$here/make_deck.py" "$dir/word-boundaries.pptx" "$dir/cases.json" || exit 1
start=$(date +%s)
lockf -k /tmp/slideglance-powerpoint.lock /bin/bash -c '
  here="$1"; dir="$2"
  osascript "$here/read_words.applescript" "$dir/word-boundaries.pptx" word-boundaries.pptx \
    > "$dir/raw.txt" 2> "$dir/error.txt" &
  pid=$!
  for i in $(seq 1 120); do
    kill -0 $pid 2>/dev/null || break
    sleep 1
  done
  if kill -0 $pid 2>/dev/null; then
    kill $pid
    echo "TIMEOUT: $(osascript "$here/../cancel-dialog.applescript")"
  fi
  wait $pid 2>/dev/null
  status=$?
  if [ $status -ne 0 ]; then
    echo "read failed ($status): $(cat "$dir/error.txt")"
    osascript "$here/../cancel-dialog.applescript" >/dev/null 2>&1
    osascript -e "tell application \"Microsoft PowerPoint\" to if (name of every presentation) contains \"word-boundaries.pptx\" then close presentation \"word-boundaries.pptx\" saving no" >/dev/null 2>&1
  fi
' _ "$here" "$dir"
echo "word-boundaries: $(( $(date +%s) - start )) s with the lock"
[ -s "$dir/raw.txt" ] || { echo "no readings"; exit 1; }
python3 -I "$here/read.py" "$dir/cases.json" "$dir/raw.txt" "$here/readings.json"

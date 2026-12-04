#!/bin/bash
# Usage: ./run.sh <out-dir> [<HD Photo file>] [<deck>...]
# Writes the probe decks into a job folder inside PowerPoint's container; for each named deck
# (every pc-open-* deck but pc-open-img-png when none is named: PowerPoint repairs that one and
# its notice stays up) PowerPoint opens it, saves it as PDF and as a PPTX copy,
# and closes it, one deck per hold of the PowerPoint lock (a deck may need repair). The PDF, the
# copy and the pictures `pdfimages` reads from the PDF are copied into <out-dir>/<deck>/.
set -u
out="$1"
shift
wdp=""
if [ $# -gt 0 ] && [ -f "$1" ]; then wdp="$1"; shift; fi
here="$(cd "$(dirname "$0")" && pwd)"
probes="$(cd "$here/.." && pwd)"
. "$probes/lib/powerpoint.sh"
. "$probes/wait-written.sh"
job="picture-corrections-$$"
dir="$HOME/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/$job"
mkdir -p "$dir" "$out"
python3 -I "$here/make_decks.py" "$dir" ${wdp:+"$wdp"} || exit 1
names=("$@")
if [ ${#names[@]} -eq 0 ]; then
  for deck in "$dir"/pc-open-*.pptx; do
    name="$(basename "$deck" .pptx)"
    [ "$name" = pc-open-img-png ] || names+=("$name")
  done
fi
start=$(date +%s)
for name in "${names[@]}"; do
  typeslides_ppt_locked /bin/bash -c '
    . "$TYPESLIDES_PPT_LIB/powerpoint.sh"
    . "$2/wait-written.sh"
    typeslides_ppt_lock
    typeslides_ppt_launch
    typeslides_ppt_refuse_if_blocked "$4.pptx" || exit 3
    typeslides_ppt_watch "$4.pptx" "$4-saved.pptx"
    TYPESLIDES_PPT_PENDING_OUTPUT="$3/$4-saved.pptx" typeslides_ppt_osascript 160 "$3/$4.out" \
      "$1/export.applescript" "$3/$4.pptx" "$3/$4.pdf" "$3/$4-saved.pptx" "$5" "$4-saved.pptx"
    status=$?
    if [ $status -ne 0 ]; then
      cat "$3/$4.out" >&2
      osascript "$2/cancel-dialog.applescript" "$4.pptx"
    else
      wait_written "$3/$4.pdf" "$3/$4-saved.pptx" || status=1
    fi
    typeslides_ppt_close_left || status=4
    # Nothing of this deck may be left on screen when the lock is released: a repair prompt
    # cancelled leaves an untitled window behind.
    if [ -n "$(python3 -I "$2/lib/powerpoint.py" blocked)$(swift "$2/screen-windows.swift")" ]; then
      osascript "$2/cancel-dialog.applescript" "$4.pptx"
      left="$(python3 -I "$2/lib/powerpoint.py" blocked)$(swift "$2/screen-windows.swift")"
      [ -n "$left" ] && { echo "PowerPoint still blocked after $4: $left" >&2; status=5; }
    fi
    exit $status
  ' _ "$here" "$probes" "$dir" "$name" "$job"
  status=$?
  echo "$name: status $status"
  mkdir -p "$out/$name"
  cp "$dir/$name.out" "$out/$name/" 2>/dev/null
  if [ $status -eq 0 ]; then
    cp "$dir/$name.pdf" "$dir/$name-saved.pptx" "$out/$name/"
    pdfimages -png "$dir/$name.pdf" "$out/$name/img"
  fi
done
echo "picture-corrections: $(( $(date +%s) - start )) s in PowerPoint; job folder $dir"

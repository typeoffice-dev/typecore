"""Sets picture corrections on screen and saves a copy, through the shape-editing probe's driver
(its Run: open, front, clicks, Escape, saved copies, closing every deck it opened on every way
out, PowerPoint hidden again at the end) under the PowerPoint lock it takes for the whole burst.
Controls are pressed and set by their accessibility title only; Escape is the only key posted.

    python3 -I drive.py <deck dir> <shot dir> <tools dir> <deck>...

For each deck named, `<deck>.json` (make_decks.py) gives per slide the pane row to set and its
value (or several rows set in turn, or a row with no value to read it only): the deck is opened once, each slide's picture is selected, 그림 서식 › 서식 창 › 그림 shows
the corrections, the row is set (온도 through its slider when its field keeps its value), the row
read back is printed, and one copy `<deck>-set.pptx` is saved after the last slide.
"""

import json
import os
import traceback
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
SE = os.path.join(HERE, "..", "shape-editing")
sys.path.insert(0, SE)
sys.path.insert(0, os.path.join(HERE, "..", "lib"))
import drive as base  # noqa: E402
import powerpoint  # noqa: E402
from drive import Run, Stop, dump  # noqa: E402
from drive import press as press_once  # noqa: E402

# The picture's centre in inches (make_decks.py: 256 by 192 pt at 1 in, 1 in).
PICTURE = (1.0 + 128 / 72, 1.0 + 96 / 72)
SECTIONS = ("그림 수정", "그림 색")


def press(name, role=None, tries=4):
    for n in range(tries):
        try:
            return press_once(name, role)
        except Stop:
            if n == tries - 1:
                raise
            time.sleep(1.0)


def ax(*args):
    out = subprocess.run([os.path.join(base.TOOLS, "ax"), *args], capture_output=True, text=True, timeout=60)
    time.sleep(1.0)
    return out.stdout.strip()


def rows(name):
    return ["|".join(r) for r in dump(name) if r[2] == name and r[0] in ("AXIncrementor", "AXSlider")]


def pane_open():
    return any(r[1].endswith("서식 닫기") for r in dump("서식 닫기"))


def show_pane():
    """그림 서식 › 서식 창 on the selected picture, its 그림 tab, both correction sections opened."""
    if not pane_open():
        press("그림 서식", "AXRadioButton")
        time.sleep(1.0)
        press("서식 창", tries=10)
        time.sleep(2.0)
    press("그림", "AXRadioButton")
    time.sleep(1.0)
    for sec in SECTIONS:
        if any(r[0] == "AXDisclosureTriangle" and r[2] == sec and r[3] == "0" for r in dump(sec)):
            press(sec, "AXDisclosureTriangle")
            time.sleep(1.0)


def set_row(name, value):
    out = ax("set", name, "AXIncrementor", value)
    time.sleep(1.5)
    after = rows(name)
    # The temperature field keeps its value the first time it is set in a session; it takes the
    # same value set again.
    if name == "온도" and not any(f"|{int(value):,}|" in r for r in after):
        out += " / again " + ax("set", name, "AXIncrementor", value)
        time.sleep(1.5)
        after = rows(name)
    return out, after


def item_deck(run, deck):
    with open(os.path.join(run.deck_dir, deck + ".json")) as f:
        plan = json.load(f)
    run.open(deck)
    m = run.front(deck)
    for k, slide in enumerate(plan):
        try:
            set_slide(run, m, deck, k, slide)
        except Exception:  # noqa: BLE001 - a probe reports any failure of one slide and goes on
            run.emit("slide-error", deck=deck, slide=k + 1, error=traceback.format_exc())
            run.escape()
    finish(run, deck)


def set_slide(run, m, deck, k, slide):
    run.go(deck, k + 1)
    run.click(m.pt(*slide.get("centre", PICTURE)))
    time.sleep(0.8)
    show_pane()
    # One row and its value, several rows set in turn, or a row and no value to read it only.
    sets = slide["set"] if isinstance(slide["set"][0], list) else [slide["set"]]
    for name, value in sets:
        before = rows(name)
        out, after = set_row(name, value) if value is not None else ("read", before)
        run.emit("set", deck=deck, slide=k + 1, name=name, value=value, out=out, before=before, after=after)
    run.shot(m, f"{deck}-{k + 1}")


def finish(run, deck):
    if pane_open():
        close = next(r[1] for r in dump("서식 닫기") if r[1].endswith("서식 닫기"))
        press(close, "AXButton")
        time.sleep(1.0)
    run.emit("pane-closed", open=pane_open())
    copy = run.save_copy(deck, f"{deck}-set")
    run.close(copy)


def main():
    powerpoint.hold_lock()
    deck_dir, shot_dir, tools = sys.argv[1:4]
    os.makedirs(shot_dir, exist_ok=True)
    base.TOOLS = tools
    run = Run(deck_dir, shot_dir, tools)
    if not powerpoint.launch():
        raise SystemExit("PowerPoint did not start")
    with run.session:
        base.ppt("activate")
        time.sleep(2.0)
        base.READINGS = {d: (lambda d: lambda r: item_deck(r, d))(d) for d in sys.argv[4:]}
        base.drive(run, sys.argv[4:])
    # Nothing of the run may be left on screen when the lock is released: a dialog or a window
    # left by a cancelled prompt is cancelled inside the same hold.
    left = powerpoint.blocked() + powerpoint.screen_windows()
    if left:
        subprocess.run(["osascript", os.path.join(HERE, "..", "cancel-dialog.applescript")], timeout=60)
        left = powerpoint.blocked() + powerpoint.screen_windows()
    print(json.dumps({"left": left}, ensure_ascii=False), flush=True)


if __name__ == "__main__":
    main()

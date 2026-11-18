"""What each 원래대로 of a picture takes off, and what Escape does to a correction slider being
dragged, read on screen in the `pc-reset` deck (make_decks.py) through drive.py's helpers, under
the PowerPoint lock it takes for the whole burst. Controls are pressed by their accessibility
title (the pane's two 원래대로 by the section they stand in); Escape is the only key posted.

    python3 -I reset.py <deck dir> <shot dir> <tools dir>

Per slide of `pc-reset.json` the picture is selected and 그림 서식 › 서식 창 › 그림 shown. A pane
or ribbon 원래대로 is pressed, or, on the last slide, 밝기's slider is held, dragged, Escape is
posted while it is held, and it is let go. The rows are printed before, during and after, and one
copy `pc-reset-set.pptx` is saved after the last slide.
"""

import importlib.util
import json
import os
import subprocess
import sys
import time
import traceback

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "lib"))
import powerpoint  # noqa: E402

# This folder's drive.py by its path: the shape-editing driver it builds on has the same name.
_spec = importlib.util.spec_from_file_location("pc_drive", os.path.join(HERE, "drive.py"))
pc = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(pc)
base = pc.base
ROWS = ("선명도", "밝기", "대비", "채도", "온도", "투명도")


def read_rows():
    return {name: pc.rows(name) for name in ROWS}


def section_reset(section):
    """The centre of the 원래대로 button of the pane section `section`: the pane lists 그림 수정
    above 그림 색, so the first 원래대로 by height is 그림 수정's."""
    buttons = sorted(
        (r for r in base.dump("원래대로") if r[0] == "AXButton" and r[1] == "원래대로"),
        key=lambda r: float(r[5]),
    )
    if len(buttons) < 2:
        raise base.Stop(f"two 원래대로 buttons expected, found {buttons}")
    row = buttons[0] if section == "그림 수정" else buttons[1]
    x, y, w, h = (float(v) for v in row[4:8])
    return x + w / 2, y + h / 2


def slider(name):
    for r in base.dump(name):
        if r[0] == "AXSlider" and name in (r[1], r[2]):
            return tuple(float(v) for v in r[4:8])
    raise base.Stop(f"no slider {name}")


def slide(run, m, k, plan):
    k = plan.get("slide", k + 1) - 1
    run.go("pc-reset", k + 1)
    run.click(m.pt(*plan["centre"]))
    time.sleep(0.8)
    pc.show_pane()
    press = plan["press"]
    run.emit("before", slide=k + 1, press=press, rows=read_rows())
    if press in ("그림 수정", "그림 색"):
        run.click(section_reset(press))
        time.sleep(1.5)
    elif press == "그림 원래대로":
        base.press("그림 원래대로")
        time.sleep(1.5)
    elif press == "그림 및 크기 원래대로":
        run.emit("candidates", rows=base.dump("원래대로"))
        menus = [r for r in base.dump("그림 원래대로") if r[0] == "AXMenuButton"]
        if menus:
            x, y, w, h = (float(v) for v in menus[0][4:8])
            run.click((x + w - 4, y + h / 2))
            time.sleep(1.0)
        base.press("그림 및 크기 원래대로")
        time.sleep(1.5)
    else:
        x, y, w, h = slider("밝기")
        start, end = (x + w / 2, y + h / 2), (x + w * (0.8 if press == "drag" else 0.3), y + h / 2)
        run.mouse("down", *start)
        run.mouse("dragto", end[0], end[1], 8)
        time.sleep(0.8)
        run.emit("held", slide=k + 1, rows=read_rows())
        if press == "drag":
            run.escape()
            time.sleep(1.0)
            run.emit("escaped", slide=k + 1, rows=read_rows())
        run.mouse("up", *end)
        time.sleep(1.5)
        run.emit("released", slide=k + 1, blocked=powerpoint.blocked())
    run.emit("after", slide=k + 1, press=press, rows=read_rows())
    run.shot(m, f"pc-reset-{k + 1}")


def main():
    powerpoint.hold_lock()
    deck_dir, shot_dir, tools = sys.argv[1:4]
    os.makedirs(shot_dir, exist_ok=True)
    base.TOOLS = tools
    run = base.Run(deck_dir, shot_dir, tools)
    if not powerpoint.launch():
        raise SystemExit("PowerPoint did not start")
    with open(os.path.join(deck_dir, "pc-reset.json")) as f:
        plan = json.load(f)
    with run.session:
        try:
            base.ppt("activate")
            time.sleep(2.0)
            run.open("pc-reset")
            m = run.front("pc-reset")
            for k, row in enumerate(plan):
                try:
                    slide(run, m, k, row)
                except Exception:  # noqa: BLE001 - a probe reports any failure of one slide and goes on
                    run.emit("slide-error", slide=k + 1, error=traceback.format_exc())
                    run.escape()
            pc.finish(run, "pc-reset")
        finally:
            for deck in list(run.decks):
                run.close(deck)
            run.hide()
    left = powerpoint.blocked() + powerpoint.screen_windows()
    if left:
        subprocess.run(["osascript", os.path.join(HERE, "..", "cancel-dialog.applescript")], timeout=60)
        left = powerpoint.blocked() + powerpoint.screen_windows()
    print(json.dumps({"left": left}, ensure_ascii=False), flush=True)


if __name__ == "__main__":
    main()

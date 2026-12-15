#!/usr/bin/env python3
"""Measure opening a snapshot and check both marked passages in a private Xvfb."""
import argparse
from contextlib import closing
import json
import os
from pathlib import Path
import signal
import sqlite3
import subprocess as sp
import tempfile
import time

from measure_linux import Display, fixture, locate, proc_memory, window_process


def revisions(path, words, single):
    """Change one word halfway through a book. Also edit the end of the short scene."""
    fixture(path, 1)
    line = "En la isla la noche era tibia y el faro seguía encendido."
    repetitions, leftover = divmod(words - 7, 24)
    half = (line + (" " if single else "\n")) * repetitions
    middle = "luz " * leftover + "Vera encontró {} huellas. "
    ending = "Al final amaneció." if words > 1500 else "Al final clareó."
    current = half + middle.format("cinco") + half + ending
    previous = half + middle.format("nueve") + half + "Al final amaneció."
    with closing(sqlite3.connect(path)) as db:
        data = json.loads(db.execute("SELECT metadata FROM nodes WHERE id=4").fetchone()[0])
        data.update(words=words, characters=len(current))
        db.execute("UPDATE nodes SET metadata=? WHERE id=4", (json.dumps(data),))
        db.execute("UPDATE bodies SET text=? WHERE id=4", (current,))
        db.execute("""INSERT INTO versions(item,title,words,text,marks)
                      VALUES(4,'Antes de la revisión',?,?,'[]')""", (words, previous))
        db.commit()
    return current, previous


def marked(display, top):
    # Xvfb, light theme. Sample green in each text column, outside the keys
    # and title bar. A single highlighted word covers over 600 pixels.
    return (display.region((145, top, 555, 80)).count(239) > 240
            and display.region((724, top, 555, 80)).count(227) > 240)


def reveal(display, x, y, top):
    start = time.perf_counter()
    sp.run(["xdotool", "mousemove", str(x), str(y), "click", "--delay", "1", "1",
            "mousemove", "1", "1"], check=True)
    while not marked(display, top):
        if time.perf_counter() - start > 10:
            raise TimeoutError("Expected both highlighted words at the selected change")
        time.sleep(.005)
    return round((time.perf_counter() - start) * 1000, 2)


def measure(display, binary, path, words, single, cycle):
    current, previous = revisions(path, words, single)
    home = str(path.parent)
    env = dict(os.environ, HOME=home, XDG_CONFIG_HOME=home, XDG_DATA_HOME=home,
               APPIMAGE_EXTRACT_AND_RUN="1", GPUI_X11_SCALE_FACTOR="1")
    app = sp.Popen([binary, path], env=env, start_new_session=True)
    try:
        locate(display)
        pid = window_process(display, app)
        time.sleep(.65)
        sp.run(["xdotool", "key", "F9"], check=True)
        time.sleep(.65)
        initial = proc_memory(pid)
        if marked(display, 330):
            raise AssertionError("The comparison should not be visible before opening a version")
        elapsed = reveal(display, 1230, 205, 330)
        time.sleep(.35)
        review = proc_memory(pid)
        if words == 1500:
            if marked(display, 651):
                raise AssertionError("The last change should still be off screen")
            reveal(display, 757, 151, 651)
        sp.run(["xdotool", "key", "Escape"], check=True)
        time.sleep(.55)
        if marked(display, 330) or marked(display, 651):
            raise AssertionError("Escape did not close the comparison")
        after = proc_memory(pid)
        display.key("q")
        if app.wait(timeout=15):
            raise RuntimeError("Lunita did not exit cleanly")
    finally:
        if app.poll() is None:
            try:
                os.killpg(app.pid, signal.SIGTERM)
            except ProcessLookupError:
                pass
            app.wait(timeout=5)
    with closing(sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)) as db:
        if (db.execute("PRAGMA integrity_check").fetchall() != [("ok",)]
                or db.execute("SELECT text FROM bodies WHERE id=4").fetchone() != (current,)
                or db.execute("SELECT text FROM versions").fetchall() != [(previous,)]):
            raise AssertionError("The scene or snapshot changed after cancelling")
    return dict(cycle=cycle, words=words, single=single, highlighted_ms=elapsed,
                initial=initial, review=review, after=after, exact=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    parser.add_argument("--runs", type=int, default=1)
    args = parser.parse_args()
    if os.getenv("LUNITA_PRIVATE_XVFB") != "1":
        parser.error("Use a private 1440x900 Xvfb and set LUNITA_PRIVATE_XVFB=1")
    if args.runs < 1:
        parser.error("At least one run is required")
    display = Display()
    for run in range(1, args.runs + 1):
        for count, one_paragraph in [(1500, False), (2_000_000, False), (2_000_000, True)]:
            with tempfile.TemporaryDirectory(prefix="lunita-comparison-") as folder:
                result = measure(display, args.executable.resolve(),
                                 Path(folder) / "La última revisión.lun", count, one_paragraph, run)
                print(json.dumps(result), flush=True)

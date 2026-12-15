#!/usr/bin/env python3
"""Exercise search, replace all and a single undo on real .lun files in a private Xvfb."""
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

from measure_linux import Display, fixture, locate, proc_memory, verify, window_process


LINE = "En el faro, Vera vio un farol. FARO de luz.\n"
# One target per ten words. The second scene contains the same targets.
CASES = {
    "literal": ("Vera", "Irene", LINE.replace("Vera", "Irene")),
    "whole-case": ("faro", "muelle", LINE.replace("faro,", "muelle,")),
    "regex": ("(Vera) (vio)", "$1 ya $2", LINE.replace("Vera vio", "Vera ya vio")),
}


def edges(line, count):
    # An italic introduction and a bold last word must survive length changes.
    at = len(line) * count - 5
    return [[0, 2, 2], [at, at + 3, 1]]


def check_scene(path, item, line, count):
    verify(path, line * count, item)
    with closing(sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)) as db:
        meta, marks = db.execute(
            "SELECT metadata,marks FROM nodes JOIN bodies USING(id) WHERE id=?", (item,)
        ).fetchone()
        node = json.loads(meta)
        if (node["words"] != len(line.split()) * count or node["characters"] != len(line) * count
                or json.loads(marks) != edges(line, count)):
            raise AssertionError(f"Incorrect counts or formatting in scene {item}")


def seed(path, count):
    fixture(path, 2)
    with closing(sqlite3.connect(path)) as db:
        for item, repeats in [(4, count), (5, 1)]:
            data = json.loads(db.execute("SELECT metadata FROM nodes WHERE id=?", (item,)).fetchone()[0])
            data.update(words=repeats * 10, characters=repeats * len(LINE))
            db.execute("UPDATE nodes SET metadata=? WHERE id=?", (json.dumps(data), item))
            db.execute("UPDATE bodies SET text=?, marks=? WHERE id=?",
                       (LINE * repeats, json.dumps(edges(LINE, repeats)), item))
        db.commit()


def click(x, y):
    sp.run(["xdotool", "mousemove", str(x), str(y), "click", "--delay", "1", "1",
            "mousemove", "1", "1"], check=True)


def key(chord):
    sp.run(["xdotool", "key", "--delay", "1", chord], check=True)


def type_text(text):
    sp.run(["xdotool", "type", "--delay", "1", text], check=True)


def wait_results(display, present):
    # Green channel of the amber match highlight (#ffedac), inside the
    # first three result rows only. Exclude inputs, buttons and the caret.
    deadline = time.perf_counter() + 20
    while time.perf_counter() < deadline:
        if (display.region((425, 408, 602, 116)).count(237) > 300) == present:
            return
        time.sleep(.005)
    raise TimeoutError("Expected highlighted matches" if present else "Replacement did not finish")


def measure(display, binary, path, mode, count, cycle):
    query, replacement, expected = CASES[mode]
    seed(path, count)
    home = str(path.parent)
    env = dict(os.environ, HOME=home, XDG_CONFIG_HOME=home, XDG_DATA_HOME=home,
               APPIMAGE_EXTRACT_AND_RUN="1", GPUI_X11_SCALE_FACTOR="1")
    app = sp.Popen([binary, path], env=env, start_new_session=True)
    try:
        locate(display)
        pid = window_process(display, app)
        time.sleep(.6)
        initial = proc_memory(pid)
        key("ctrl+h")
        time.sleep(.55)
        if mode == "whole-case":
            click(860, 272)
            click(946, 272)
        if mode == "regex":
            click(1034, 272)
        time.sleep(.15)
        wait_results(display, False)
        start = time.perf_counter()
        type_text(query)
        wait_results(display, True)
        search_ms = (time.perf_counter() - start) * 1000
        listed = proc_memory(pid)
        key("Tab")
        type_text(replacement)
        time.sleep(.25)
        start = time.perf_counter()
        click(873, 624)
        wait_results(display, False)
        applied_ms = (time.perf_counter() - start) * 1000
        applied = proc_memory(pid)
        # Keep the dialog open through autosave, then check every character.
        check_scene(path, 4, expected, count)
        check_scene(path, 5, LINE, 1)
        key("Escape")
        time.sleep(.5)
        display.key("z")
        time.sleep(.15)
        display.key("s")
        check_scene(path, 4, LINE, count)
        display.key("q")
        if app.wait(timeout=20):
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
                or db.execute("SELECT text FROM bodies WHERE id=5").fetchone() != (LINE,)
                or db.execute("SELECT text FROM bodies WHERE id=4").fetchone() != (LINE * count,)):
            raise AssertionError("Unexpected manuscript after undo and close")
    return dict(cycle=cycle, mode=mode, words=count * 10, matches=count,
                search_ms=round(search_ms, 2), applied_ms=round(applied_ms, 2),
                initial=initial, listed=listed, applied=applied, exact=True, undo=True, isolated=True, styles=True, counts=True)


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
        for case, n in [("literal", 150), ("literal", 200_000), ("whole-case", 200_000), ("regex", 200_000)]:
            with tempfile.TemporaryDirectory(prefix="lunita-replace-") as tmp:
                result = measure(display, args.executable.resolve(), Path(tmp) / "La isla.lun", case, n, run)
                print(json.dumps(result), flush=True)

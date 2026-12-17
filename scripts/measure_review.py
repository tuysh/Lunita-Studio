#!/usr/bin/env python3
"""Time native Spanish review from the start to one error in the last word."""
import argparse
from contextlib import closing
import json
import os
from pathlib import Path
import sqlite3
import subprocess as sp
import tempfile
import time

from measure_linux import Display, INK, cpu_seconds, fixture, proc_memory, verify
from smoke_paste import editor


# Fixed, deliberately small vocabulary. This is a test of traversing text
# and disk-backed scenes, not an estimate of accuracy on arbitrary prose.
LINES = (
    "Antes de partir, las mujeres salieron de casa en silencio.",
    "El viejo pescador conoce los caminos que llevan al puerto.",
    "Aquella noche, las luces del barco brillaban sobre el agua.",
    "Al otro lado del mar, la lluvia cubría la costa.",
    "Nadie sabía que la isla guardaba el último secreto familiar.",
)
LAST = "La niña aún recuerda las palabras de aquella vieja cancion."


def project(path, count, words):
    fixture(path, count)
    if words % 50 or any(len(line.split()) != 10 for line in (*LINES, LAST)):
        raise ValueError("Unexpected word count")
    lines = "\n".join(LINES)
    normal = ((lines + "\n") * (words // 50)).rstrip()
    error = normal[:-len(LINES[-1])] + LAST
    with closing(sqlite3.connect(path)) as db:
        for key in range(4, count + 4):
            text = normal if key != count + 3 else error
            data = json.loads(db.execute("SELECT metadata FROM nodes WHERE id=?", (key,)).fetchone()[0])
            data.update(words=words, characters=len(text))
            db.execute("UPDATE nodes SET metadata=? WHERE id=?", (json.dumps(data), key))
            db.execute("UPDATE bodies SET text=? WHERE id=?", (text, key))
        db.commit()
    return normal, error


def xdo(*args):
    sp.run(["xdotool", *args], timeout=10, check=True)


def measure(display, binary, path, scenes, words, cycle):
    normal, error = project(path, scenes, words)
    last = scenes + 3
    with editor(display, binary, path) as pid:
        time.sleep(.45)  # Let live underlining initialize the shared dictionary.
        if scenes > 1:
            xdo("key", "F3")
            time.sleep(.55)
            xdo("mousemove", "1216", "130", "click", "1")
            time.sleep(.35)
            xdo("mousemove", "1244", "216")
        before = proc_memory(pid)
        cpu = cpu_seconds(pid)
        start = time.perf_counter()
        if scenes > 1:
            xdo("click", "--delay", "1", "1", "mousemove", "1", "1")
        else:
            xdo("key", "F3")
        # Wait for the filled suggestion button. Applying it to the actual
        # manuscript below also verifies the destination, word and spelling.
        display.wait((1190, 215, 218, 220), lambda p: p.translate(INK).count(1) > 4600, seconds=30)
        elapsed = time.perf_counter() - start
        cpu = cpu_seconds(pid) - cpu
        after = proc_memory(pid)
        xdo("key", "Return")
        display.key("s")
        verify(path, error.removesuffix("cancion.") + "canción.", last)
        display.key("z")
        display.key("s")
        verify(path, error, last)
        xdo("key", "Escape")
        time.sleep(.3)
    with closing(sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)) as db:
        if db.execute("PRAGMA integrity_check").fetchall() != [("ok",)]:
            raise AssertionError("Invalid .lun database")
        rows = db.execute("SELECT id,text FROM bodies WHERE id>3 ORDER BY id")
        for expected in range(4, last + 1):
            if rows.fetchone() != (expected, error if expected == last else normal):
                raise AssertionError(f"Unexpected text in scene {expected - 3}")
    return dict(case=f"review-{scenes}-{words}", cycle=cycle, scenes=scenes,
                words=scenes*words, first_suggestion_ms=round(1000*elapsed, 2),
                cpu_ms=round(1000*cpu, 2), before=before, after=after, exact=True, undo=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    parser.add_argument("--runs", type=int, default=3)
    args = parser.parse_args()
    if os.environ.get("LUNITA_PRIVATE_XVFB") != "1":
        parser.error("Use a private 1440x900 Xvfb with LUNITA_PRIVATE_XVFB=1")
    os.environ["GPUI_X11_SCALE_FACTOR"] = "1"
    display = Display()
    for cycle in range(1, args.runs + 1):
        for scenes, words in [(1, 50_000), (1_000, 1000), (1, 2_000_000)]:
            with tempfile.TemporaryDirectory(prefix="lunita-review-") as folder:
                result = measure(display, args.executable.resolve(), Path(folder) / "Muestra.lun",
                                 scenes, words, cycle)
                print(json.dumps(result), flush=True)

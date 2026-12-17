#!/usr/bin/env python3
"""Type immediately after a large external paste. Run only on a private Xvfb."""
import argparse
from contextlib import contextmanager
import os
from pathlib import Path
import signal
import sqlite3
import subprocess as sp
import tempfile
import time

from measure_linux import Display, INK, fixture, locate, manuscript, percentiles, verify, window_process


@contextmanager
def editor(display, binary, path, reopening=False):
    home = str(path.parent)
    env = dict(os.environ, HOME=home, XDG_DATA_HOME=home, XDG_CONFIG_HOME=home,
               APPIMAGE_EXTRACT_AND_RUN="1")
    app = sp.Popen([binary, path], env=env, start_new_session=True)
    try:
        # A re-opened story can have its cursor at the very end of the text.
        locate(display, home=reopening)
        if reopening:
            def has_text(pixels):
                return max(pixels) > 245 and pixels.translate(INK).count(1) > 35

            # Wait for the project title first. The opening message can also
            # draw text in the middle of the otherwise empty viewport.
            sp.run(["xdotool", "search", "--sync", "--onlyvisible", "--name", "^Muestra"],
                   stdout=sp.DEVNULL, check=True, timeout=15)
            display.wait((388, 550, 465, 78), has_text, seconds=15)
            display.key("Home")
            display.wait((400, 271, 160, 39), has_text)
        time.sleep(.4)
        yield window_process(display, app)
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


def trial(display, binary, path, count, width):
    fixture(path, 1)
    text = manuscript(count, width)
    expected = text + "xxxxxxOriginal."
    clip = sp.Popen(["xclip", "-quiet", "-selection", "clipboard"], stdin=sp.PIPE,
                    stdout=sp.DEVNULL, stderr=sp.DEVNULL)
    try:
        clip.stdin.write(text.encode())
        clip.stdin.close()
        with editor(display, binary, path):
            start = time.perf_counter()
            display.key("v")
            # Do not wait for the first paint or for the clipboard transfer.
            for _ in range(6):
                display.key("x", False)
                time.sleep(.008)
            display.key("s")
            verify(path, expected)
            elapsed = (time.perf_counter() - start) * 1000
    finally:
        if clip.poll() is None:
            clip.terminate()
        clip.wait(timeout=5)

    with editor(display, binary, path, reopening=True):
        timings = []
        for _ in range(36):
            timings.append(display.timed_key((385, 269, 615, 42), "x", False))
            time.sleep(.05)
        expected = "x" * 36 + expected
        # Close with edits still pending. This also checks the shutdown flush.
    verify(path, expected)
    db = sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)
    try:
        if db.execute("PRAGMA integrity_check").fetchall() != [("ok",)]:
            raise AssertionError("SQLite integrity check failed")
    finally:
        db.close()
    print(f"{count} words, {width} per paragraph. Paste + 6 keys + save verified in "
          f"{elapsed:.2f} ms. After reopening: {percentiles(timings)}. All 42 keys retained.",
          flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    args = parser.parse_args()
    if os.getenv("LUNITA_PRIVATE_XVFB") != "1":
        parser.error("Use a private 1440x900 Xvfb and set LUNITA_PRIVATE_XVFB=1")
    display = Display()
    for count, width in [(500_000, 12), (2_000_000, 2_000_000), (2_000_000, 12)]:
        with tempfile.TemporaryDirectory(prefix="lunita-paste-") as folder:
            trial(display, args.executable.resolve(), Path(folder) / "Prueba con ñ — 1.lun",
                  count, width)

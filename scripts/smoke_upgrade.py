#!/usr/bin/env python3
"""Exercise a .lun made by each previous release and a rollback on a disposable copy."""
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
from zipfile import ZipFile

from measure_linux import Display, has_text, legacy_page, locate, welcome_regions, window_process
from smoke_paste import editor


def keys(*chords):
    sp.run(["xdotool", "key", "--delay", "60", *chords], check=True, timeout=10)


def require(condition, message):
    if not condition:
        raise AssertionError(message)


def original(display, home, binary):
    # The earlier release creates the project and the preferences itself.
    moon, body = welcome_regions(legacy_page(binary))
    env = dict(os.environ, HOME=str(home), XDG_DATA_HOME=str(home), XDG_CONFIG_HOME=str(home),
               APPIMAGE_EXTRACT_AND_RUN="1")
    app = sp.Popen([binary], env=env, start_new_session=True)
    try:
        locate(display, home=True)
        window_process(display, app)
        display.wait(moon, lambda a: max(a) > 177 and min(a) < 90)
        time.sleep(.6)
        display.key("e")
        display.wait(body, has_text)
        time.sleep(.5)
        display.key("Home")
        with sp.Popen(["xclip", "-quiet", "-selection", "clipboard"],
                      stdin=sp.PIPE, stdout=sp.DEVNULL, stderr=sp.DEVNULL) as clip:
            try:
                clip.stdin.write("Ámbar 🌙 ".encode())
                clip.stdin.close()
                time.sleep(.15)
                display.key("v")
                time.sleep(.65)
            finally:
                if clip.poll() is None:
                    clip.terminate()
        display.key("Home")
        display.key("q")
        require(app.wait(timeout=15) == 0, "Could not close previous version")
    finally:
        if app.poll() is None:
            try:
                os.killpg(app.pid, signal.SIGTERM)
            except ProcessLookupError:
                pass
            app.wait(timeout=5)
    return home / "lunita-studio" / "La última marea.lun"


def state(path):
    with closing(sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)) as db:
        require(db.execute("PRAGMA integrity_check").fetchall() == [("ok",)], "SQLite integrity")
        require(not db.execute("PRAGMA foreign_key_check").fetchall(), "Orphaned rows")
        project = db.execute("SELECT * FROM project").fetchone()
        active = project[-1]
        nodes = {key: json.loads(meta) for key, meta in db.execute("SELECT * FROM nodes")}
        bodies = {key: (text, json.loads(marks)) for key, text, marks in db.execute("SELECT * FROM bodies")}
        text, marks = bodies.pop(active)
        for field in ("words", "characters"):
            nodes[active].pop(field)
        annotations = []
        if db.execute("SELECT 1 FROM sqlite_schema WHERE name='comments'").fetchone():
            annotations = db.execute("SELECT item,first,last,excerpt,note FROM comments").fetchall()
        return (project, nodes, bodies), text, marks, annotations


def trial(display, home, previous, current):
    old = original(display, home, previous)
    path = home / old.name
    old.rename(path)
    manifest, text, marks, notes = state(path)
    require(text.startswith("Ámbar 🌙 ") and marks and not notes, "Expected styled legacy project")
    copies = home / "lunita-studio" / "copias"
    before = set(copies.glob("lunita-*.zip"))
    with editor(display, current, path):
        keys("ctrl+Home", *(["shift+Right"] * 5), "ctrl+alt+m")
        box = (180, 303, 36, 18)
        display.wait(box, lambda pixels: max(pixels) < 225)
        time.sleep(.35)
        keys("n", "o", "t", "a", "ctrl+Return")
        display.wait(box, lambda pixels: max(pixels) >= 225)
        time.sleep(.35)
        keys("ctrl+Home", "shift+h", "o", "y", "space", "ctrl+Home")
    data, edited, styles, annotations = state(path)
    require(manifest == data, "Project metadata, order or other documents changed")
    require(edited == "Hoy " + text, "Unicode prose changed")
    require(styles == [[a+4, b+4, bits] for a, b, bits in marks], "Formatting lost")
    active = manifest[0][-1]
    require(annotations == [(active, 4, 9, "Ámbar", "nota")], "Annotation did not follow text")
    after = set(copies.glob("lunita-*.zip"))
    require(before < after and len(after - before) == 1, "Expected one new automatic backup")
    rollback = home / "Otra versión.lun"
    with ZipFile(next(iter(after - before))) as backup:
        rollback.write_bytes(backup.read("historia.lun"))
    require(state(path) == state(rollback), "Backup did not preserve the upgraded project")
    # Never point the old binary at the upgraded original.
    with editor(display, previous, rollback):
        keys("ctrl+Home", "x")
    _, changed, _, saved = state(rollback)
    require(changed == "x" + edited, "Legacy edit failed")
    # 1.2 introduced both the new editor layout and anchored comments.
    span = (None, None) if legacy_page(previous) else (5, 10)
    require(saved == [(active, *span, "Ámbar", "nota")], "Stale annotation after rollback")
    require(state(path) == (data, edited, styles, annotations), "Original was modified")
    print(f"{previous.name} → {current.name}: upgrade, comments, backup and rollback OK", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("current", type=Path)
    parser.add_argument("previous", type=Path, nargs="+")
    args = parser.parse_args()
    if os.getenv("LUNITA_PRIVATE_XVFB") != "1":
        parser.error("Use a private 1440x900 Xvfb and set LUNITA_PRIVATE_XVFB=1")
    display = Display()
    for release in args.previous:
        with tempfile.TemporaryDirectory(prefix="lunita-upgrade-") as folder:
            trial(display, Path(folder), release.resolve(), args.current.resolve())

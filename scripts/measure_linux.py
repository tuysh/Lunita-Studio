#!/usr/bin/env python3
"""Reproducible X11 integration benchmark. Run only in a private Xvfb display.

The process sees a temporary HOME, data directory and synthetic SQLite projects.
No measurements are taken from a real desktop or a user's manuscripts.
"""
import argparse
import ctypes as c
from contextlib import ExitStack
from functools import cache
import json
import math
import os
from pathlib import Path
import signal
import sqlite3
from statistics import median
import subprocess as sp
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
NOW = time.perf_counter
W, H = 1440, 900
# First line under both the old centered heading and the new left-aligned
# one. Include smaller text and a visible inspector on upgraded desktops.
FIRST_LINE = (368, 209, 186, 97)


@cache
def legacy_page(binary):
    # Run before the timer and once per executable, including AppImages.
    with tempfile.TemporaryDirectory(prefix="lunita-version-") as tmp:
        env = dict(os.environ, HOME=tmp, XDG_DATA_HOME=tmp, XDG_CONFIG_HOME=tmp,
                   APPIMAGE_EXTRACT_AND_RUN="1")
        version = sp.check_output([binary, "--version"], text=True, env=env, timeout=15)
    return version.startswith(("Lunita Studio 1.0.", "Lunita Studio 1.1."))


def typing_box(legacy):
    # Sample the glyphs near the start of the first line. Avoid the
    # second line and live proofing marks that arrive asynchronously.
    return (395, 282, 550, 16) if legacy else (418, 236, 550, 18)


def manuscript(count, width):
    lexicon = "La noche cubria el puerto mientras los barcos volvian a casa sin luces por el canal".split()
    words = [str(i) if i % 13 == 0 else lexicon[i % len(lexicon)] for i in range(count)]
    return "\n".join(" ".join(words[i:i + width]) for i in range(0, count, width))


def fixture(path, count, inert_mib=0, long=False, planning=False):
    # Version 1 fixture, independent from the UI and production disk adapter.
    db = sqlite3.connect(path)
    db.executescript((ROOT / "crates/storage/src/schema.sql").read_text())
    db.execute("INSERT INTO project VALUES(1,'Muestra',0,?,4)", (count + 4,))
    sample = manuscript(50_000 if long else 120, 100)
    chapter = manuscript(50_000, 100) if planning else None
    for key in range(1, count + 4):
        folder = key <= 3
        title = ["", "Manuscrito", "Investigación", "Papelera"][key] if folder else f"Escena {key-3:04}"
        body = chapter if planning and key <= 104 else sample
        text = "" if folder else f"{key-3:04} · {body}"
        synopsis = f"Escena {key-3:04}" if planning and not folder else ""
        if not folder and count == 1 and not long:
            text = "Original."
        node = dict(parent=None if folder else 1, children=list(range(4, count+4)) if key == 1 else [],
                    folder=folder, title=title, original=None, status=1, label="", synopsis=synopsis, notes="",
                    goal=0, compile=True, words=len(text.split()) - int(" · " in text), characters=len(text))
        db.execute("INSERT INTO nodes VALUES(?,?)", (key, json.dumps(node)))
        db.execute("INSERT INTO bodies VALUES(?,?,'[]')", (key, text))
    if inert_mib:
        # Dummy payload, never referenced by Lunita. Not attachment support.
        db.execute("CREATE TABLE unused(payload BLOB)")
        db.execute("INSERT INTO unused VALUES(zeroblob(?))", (inert_mib * 1024**2,))
    db.commit()
    db.close()


def proc_memory(pid):
    def read(name):
        pairs = (line.split(":", 1) for line in Path(f"/proc/{pid}/{name}").read_text().splitlines())
        return {k: int(v.split()[0]) / 1024 for k, v in pairs if v.endswith(" kB")}
    status = read("status")
    return dict(rss=round(status["VmRSS"], 2), peak=round(status["VmHWM"], 2),
                pss=round(read("smaps_rollup")["Pss"], 2))


def window_process(display, launcher):
    """AppImage may fork the actual GUI. Account only for the window owner."""
    pid = int(sp.check_output(["xdotool", "getwindowpid", str(display.win)]))
    # The harness starts each target in its own session. Only accept a process
    # launched for this trial, even if an unexpected X11 window matches by name.
    if os.getsid(pid) != launcher.pid:
        raise RuntimeError("The test window does not belong to the launched application")
    return pid


def cpu_seconds(pid):
    fields = Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()
    return (int(fields[11]) + int(fields[12])) / os.sysconf("SC_CLK_TCK")


def percentiles(values):
    def p(q):
        return round(sorted(values)[math.ceil(len(values)*q)-1], 2)
    return dict(n=len(values), p50_ms=p(.5), p95_ms=p(.95))


class Image(c.Structure):
    _fields_ = [("width", c.c_int), ("height", c.c_int), ("offset", c.c_int),
                ("format", c.c_int), ("data", c.c_void_p)]


class Display:
    """Read small regions of the test window and send synthetic XTest keystrokes."""
    def __init__(self):
        self.x = c.CDLL("libX11.so.6")
        self.xt = c.CDLL("libXtst.so.6")
        p, i, u = c.c_void_p, c.c_int, c.c_ulong
        self.x.XOpenDisplay.restype = p
        self.x.XGetImage.argtypes = [p, u, i, i, i, i, u, i]
        self.x.XGetImage.restype = c.POINTER(Image)
        self.x.XDestroyImage.argtypes = [c.POINTER(Image)]
        self.x.XFlush.argtypes = [p]
        self.x.XStringToKeysym.restype = u
        self.x.XKeysymToKeycode.argtypes = [p, u]
        self.xt.XTestFakeKeyEvent.argtypes = [p, c.c_uint, i, u]
        self.handle = self.x.XOpenDisplay(None)
        if not self.handle:
            raise RuntimeError("XOpenDisplay failed")
        self.codes = {}
        for name in ["Control_L", *"abcdefghijklmnopqrstuvwxyz", "space", "1", "2", "3", "Next", "Prior", "Home", "End"]:
            self.codes[name] = self.x.XKeysymToKeycode(self.handle, self.x.XStringToKeysym(name.encode()))

    def key(self, name, ctrl=True):
        keys = (["Control_L"] if ctrl else []) + [name]
        for k in keys:
            self.xt.XTestFakeKeyEvent(self.handle, self.codes[k], 1, 0)
        for k in reversed(keys):
            self.xt.XTestFakeKeyEvent(self.handle, self.codes[k], 0, 0)
        self.x.XFlush(self.handle)

    def region(self, box):
        x, y, width, height = box
        image = self.x.XGetImage(self.handle, self.win, x, y, width, height, -1, 2)
        # Xvfb 24-bit, little endian, 32 bits per pixel. Sample green channel.
        try:
            return c.string_at(image.contents.data, width*height*4)[1::4]
        finally:
            self.x.XDestroyImage(image)

    def wait(self, box, test, seconds=7):
        start = NOW()
        while NOW()-start < seconds:
            result = self.region(box)
            if test(result):
                return result
            time.sleep(.001)
        raise RuntimeError(f"Expected ink change in {box} within {seconds}s")

    def timed_key(self, box, name, ctrl=True):
        before = self.region(box)
        start = NOW()
        self.key(name, ctrl)
        self.wait(box, lambda pixels: pixels != before and min(pixels) < 150)
        return (NOW()-start)*1000


def locate(display, home=False):
    cmd = ["xdotool", "search", "--onlyvisible", "--name", "Lunita"]
    stop = NOW()+12
    while NOW()<stop:
        output = sp.run(cmd, stdout=sp.PIPE, check=False).stdout.splitlines()
        if output:
            break
        time.sleep(.005)
    else:
        raise TimeoutError("Test window failed to appear")
    display.win = int(output[0])
    window = str(display.win)
    sp.run(["xdotool", "windowmove", window, "0", "0", "windowsize", "--sync", window,
            str(W), str(H), "windowfocus", window, "mousemove", "1", "1"], check=True)
    if home:
        return
    # First body glyphs, not chrome or a splash screen.
    display.wait(FIRST_LINE, has_text)


INK = bytes(int(i < 160) for i in range(256))


def has_text(pixels):
    return max(pixels) > 245 and pixels.translate(INK).count(1) > 35


def verify(path, expected, item=4):
    # The writer may hold an exclusive lock during fsync. SQLite's default
    # five-second busy timeout would abort before our seven-second deadline.
    timeout = 7
    deadline = NOW() + timeout
    db = sqlite3.connect(f"file:{path}?mode=ro", uri=True, timeout=timeout)
    try:
        while True:
            row = db.execute("SELECT text FROM bodies WHERE id=?", (item,)).fetchone()
            if row and row[0] == expected:
                return
            if NOW() >= deadline:
                actual = f"{len(row[0])} chars" if row else "no row"
                raise AssertionError(f"Persistence mismatch. Expected {len(expected)} chars, got {actual}")
            time.sleep(.01)
    finally:
        db.close()


def proofreading(display, path):
    """Exercise the installed dictionary, not the test build or a system spellchecker."""
    def saved(expected):
        display.key("s")
        verify(path, expected)

    display.key("a")
    sp.run(["xdotool", "type", "--delay", "45", "arbol "], check=True, timeout=10)
    saved("árbol ")
    display.key("z")
    saved("arbol ")

    source = "Una cancion junto al al mar. 🌙"
    clipboard = sp.Popen(["xclip", "-quiet", "-selection", "clipboard"], stdin=sp.PIPE,
                         stdout=sp.DEVNULL, stderr=sp.DEVNULL)
    try:
        clipboard.stdin.write(source.encode("utf-8"))
        clipboard.stdin.close()
        time.sleep(.15)
        display.key("a")
        display.key("v")
        saved(source)
    finally:
        if clipboard.poll() is None:
            clipboard.terminate()
        clipboard.wait()

    display.key("Home")
    start = NOW()
    sp.run(["xdotool", "key", "F3"], check=True, timeout=10)
    # The first primary suggestion spans the width of the right panel.
    # Count filled pixels rather than matching a font or a color exactly.
    display.wait((1190, 215, 218, 220), lambda p: p.translate(INK).count(1) > 4600)
    latency = (NOW() - start) * 1000
    sp.run(["xdotool", "key", "Return"], check=True, timeout=10)
    saved("Una canción junto al al mar. 🌙")
    time.sleep(.35)
    sp.run(["xdotool", "key", "Return"], check=True, timeout=10)
    saved("Una canción junto al mar. 🌙")
    display.key("z")
    saved("Una canción junto al al mar. 🌙")
    return dict(first_suggestion_ms=round(latency, 2), exact=True, undo=True,
                paste_unchanged=True, autocorrect=True, repetition=True)


def editorial_workflow(display, path):
    """Keep private data in the project and its backup, never in the published book."""
    from xml.etree import ElementTree
    from zipfile import ZipFile

    def key(name):
        sp.run(["xdotool", "key", "--delay", "45", name], check=True, timeout=10)

    def type_text(text):
        sp.run(["xdotool", "type", "--delay", "35", text], check=True, timeout=10)

    def overlay(visible):
        # The overlay dims the light sidebar. Ignore the center of a dialog
        # as its size varies with the number of results.
        display.wait((180, 303, 36, 18), lambda pixels: (max(pixels) < 225) == visible)
        time.sleep(.35)

    display.key("a")
    key("ctrl+alt+m")
    overlay(True)
    type_text("Privado")
    key("ctrl+Return")
    overlay(False)
    display.key("Home")
    type_text("Una ")
    display.key("s")
    verify(path, "Una Original.")
    check_annotation(path)

    key("ctrl+shift+p")
    overlay(True)
    type_text("exportar a Word")
    key("Return")
    # The palette closes, then the native compilation form takes focus.
    time.sleep(.65)
    overlay(True)
    key("Return")
    output = path.with_name("Muestra.docx")
    deadline = NOW() + 10
    while not output.exists():
        if NOW() > deadline:
            raise RuntimeError("The command palette did not create the expected Word file")
        time.sleep(.05)
    with ZipFile(output) as doc:
        text = "".join(ElementTree.fromstring(doc.read("word/document.xml")).itertext())
        if "Una Original." not in text or any(b"Privado" in doc.read(name) for name in doc.namelist()):
            raise RuntimeError("DOCX contents or privacy check failed")
    overlay(False)
    return dict(exact=True, command_palette=True, private_comment=True, docx=True)


def check_annotation(path):
    with sqlite3.connect(f"file:{path}?mode=ro", uri=True) as db:
        saved = db.execute("SELECT text FROM bodies WHERE id=4").fetchone()
        comments = db.execute("SELECT first,last,note,excerpt FROM comments WHERE item=4").fetchall()
        net = db.execute("SELECT SUM(net) FROM writing_days").fetchone()
        if saved != ("Una Original.",) or comments != [(4, 13, "Privado", "Original.")] or net != (1,):
            raise RuntimeError(f"Lost passage, note or daily progress in {path.name}")


def check_archive(home):
    from zipfile import ZipFile

    backups = list((home/"lunita-studio"/"copias").glob("lunita-*.zip"))
    if len(backups) != 1:
        raise RuntimeError("Expected one automatic backup after closing")
    with ZipFile(backups[0]) as archive:
        if archive.testzip() is not None or json.loads(archive.read("lunita.json"))["manual"]:
            raise RuntimeError("Invalid backup")
        copy = home/"recovered.lun"
        copy.write_bytes(archive.read("historia.lun"))
        check_annotation(copy)


def paste(display, path, pid, text, crlf=False):
    clipboard = sp.Popen(["xclip", "-quiet", "-selection", "clipboard"], stdin=sp.PIPE,
                         stdout=sp.DEVNULL, stderr=sp.DEVNULL)
    try:
        source = text.replace("\n", "\r\n") if crlf else text
        clipboard.stdin.write(source.encode())
        clipboard.stdin.close()
        time.sleep(.15)
        box = (380, 444, 635, 78)
        if min(display.region(box)) < 200:
            raise AssertionError("Paste measurement region is not empty")
        before = proc_memory(pid)
        start = NOW()
        display.key("v")
        display.wait(box, lambda data: data.translate(INK).count(1)>90, seconds=30)
        visible = NOW()
        presented = proc_memory(pid)
        display.key("s")
        verify(path, text+"Original.")
        saved = NOW()
        time.sleep(.5)
        after = proc_memory(pid)
        display.key("z")
        display.key("s")
        verify(path, "Original.")
        display.wait(box, lambda pixels: min(pixels) >= 200)
        return dict(paste_ms=round((visible-start)*1000, 2), verified_ms=round((saved-start)*1000, 2),
                    before=before, after=after, presented=presented,
                    paste_peak=round(presented["peak"]-before["peak"], 2),
                    extra_rss=round(after["rss"]-before["rss"], 2),
                    exact=True, undo=True)
    finally:
        if clipboard.poll() is None:
            clipboard.terminate()
        clipboard.wait()


def repeated_paste(display, path, pid, text):
    # Keep the undo stack, allocator and graphics caches alive. Use a new
    # clipboard owner each time to reproduce external paste operations.
    cold = paste(display, path, pid, text)
    samples = [paste(display, path, pid, text) for _ in range(20)]
    return dict(cold=cold, samples=samples,
                warm=percentiles([r["paste_ms"] for r in samples]),
                saved=percentiles([r["verified_ms"] for r in samples]),
                last=proc_memory(pid), exact=True, undo=True)


def travel(display, pid, count, box):
    # Wait for the unique document number in the text or the inspector.
    first = display.region(box)
    times = []
    memory = []
    for _ in range(2):
        for direction in ["Next", "Prior"]:
            for _ in range(min(count-1, 100)):
                times.append(display.timed_key(box, direction))
                time.sleep(.012)
        time.sleep(.25)
        if display.region(box) != first:
            raise AssertionError("Navigation did not return to the first document")
        memory.append(proc_memory(pid))
    return dict(switch=percentiles(times), after_roundtrips=memory)


def logical_reads(pid):
    # rchar counts logical reads, including page-cache hits and unrelated descriptors.
    fields = dict(line.split(": ") for line in Path(f"/proc/{pid}/io").read_text().splitlines())
    return int(fields["rchar"])


def plan(display, path, pid, count, cards, legacy):
    display.key("2" if cards else "3")
    heading = (280, 72, 98, 30) if legacy else (352, 76, 103, 36)
    display.wait(heading, lambda data: data.translate(INK).count(1) > 120)
    time.sleep(.4)
    before = proc_memory(pid)
    start = logical_reads(pid)
    # The numbered synopsis sits in the inspector, outside the scrolling list.
    samples = travel(display, pid, count, box=(1190, 158, 142, 36))
    reads = logical_reads(pid) - start
    # Leave planning on a different scene. Check the loaded prose itself.
    display.timed_key((1190, 158, 142, 36), "Next")
    display.key("1")
    display.wait(heading, lambda data: data.translate(INK).count(1) < 100)
    display.wait(FIRST_LINE, has_text)
    time.sleep(.4)
    display.key("Home")
    display.key("x", False)
    display.key("s")
    verify(path, "x0002 · " + manuscript(50_000, 100), item=5)
    return dict(samples, plan_start=before, logical_read_mib=round(reads / 1024**2, 2), exact=True)


def idle_usage(pid, seconds):
    if seconds <= 0:
        return {}
    # The main thread blocks between X11 events. Count voluntary context
    # switches independently of the process-wide CPU tick resolution.
    def main_switches():
        status = Path(f"/proc/{pid}/status").read_text()
        return int(next(line.split()[1] for line in status.splitlines()
                        if line.startswith("voluntary_ctxt_switches:")))

    switches = main_switches()
    before = cpu_seconds(pid)
    begin = NOW()
    time.sleep(seconds)
    elapsed = NOW() - begin
    percent = 100 * (cpu_seconds(pid) - before) / elapsed
    return dict(idle_seconds=seconds, idle_percent_one_core=round(percent, 3),
                idle_main_switches_s=round((main_switches() - switches) / elapsed, 2))


def typing(display, path, pid, legacy, paced):
    box = typing_box(legacy)
    samples = []
    before = cpu_seconds(pid)
    begin = NOW()
    for _ in range(36):
        key_start = NOW()
        samples.append(display.timed_key(box, "x", False))
        # Include the rest of the interval up to the next key, including
        # the final key. Never send catch-up bursts on a slower machine.
        time.sleep(max(0, key_start + .2 - NOW()) if paced else .018)
    elapsed = NOW() - begin
    used = cpu_seconds(pid) - before
    display.key("s")
    verify(path, "x"*36+"0001 · "+manuscript(50_000, 100))
    return dict(typing=percentiles(samples), exact=True, typing_seconds=round(elapsed, 3),
                typing_cpu_seconds=round(used, 3), typing_percent_one_core=round(100 * used / elapsed, 3))


def wake_editor(display, path, pid, legacy, idle):
    """Exercise frame requests after inactivity and after hiding the window."""
    box = typing_box(legacy)
    window = str(display.win)
    time.sleep(1)
    result = idle_usage(pid, idle)
    result["first_key_ms"] = round(display.timed_key(box, "x", False), 2)
    verify(path, "xOriginal.")
    before = display.region(box)
    sp.run(["xdotool", "windowunmap", "--sync", window], check=True, timeout=5)
    time.sleep(.25)
    sp.run(["xdotool", "windowmap", "--sync", window, "windowfocus", window],
           check=True, timeout=5)
    display.wait(box, lambda pixels: pixels == before)
    time.sleep(.5)
    result["restored_key_ms"] = round(display.timed_key(box, "y", False), 2)
    verify(path, "xyOriginal.")
    result.update(exact=True, restored=True)
    return result


def uninterrupted_typing(display, path, pid, phrase="x"*60, sample_memory=False):
    """Keep every gap below the debounce time. Read the persisted text before stopping."""
    memory = []
    before = cpu_seconds(pid)
    start = NOW()
    last = start
    longest = 0
    for i, char in enumerate(phrase, 1):
        now = NOW()
        longest = max(longest, now - last)
        last = now
        display.key("space" if char == " " else char, False)
        if sample_memory and i % 5 == 0:
            time.sleep(max(0, now + .1 - NOW()))
            memory.append(proc_memory(pid))
        time.sleep(max(0, now + .2 - NOW()))
    elapsed = NOW() - start
    used = cpu_seconds(pid) - before
    if max(longest, NOW() - last) >= .5:
        raise AssertionError("Writing cadence interrupted by the host")
    db = sqlite3.connect(f"file:{path}?mode=ro", uri=True)
    try:
        text, = db.execute("SELECT text FROM bodies WHERE id=4").fetchone()
    finally:
        db.close()
    original = "0001 · " + manuscript(50_000, 100)
    committed = len(text) - len(original)
    if not (0 < committed < len(phrase) and text == phrase[:committed] + original):
        raise AssertionError("No consistent intermediate save while typing")
    verify(path, phrase + original)
    result = dict(typed=len(phrase), maximum_gap_ms=round(longest*1000, 2),
                  saved_while_typing=committed, final_save_ms=round((NOW()-last)*1000, 2),
                  typing_percent_one_core=round(100*used/elapsed, 3), exact=True)
    if memory:
        result.update(typing_seconds=round(elapsed, 3), typing_cpu_seconds=round(used, 3),
                      typing_rss=round(median(m["rss"] for m in memory), 3),
                      typing_pss=round(median(m["pss"] for m in memory), 3), saved=proc_memory(pid))
    return result


def welcome_regions(legacy):
    # Moon on the first launch and first paragraph of the editable example.
    if legacy:
        return (166, 105, 95, 37), (400, 271, 160, 39)
    return (309, 211, 88, 115), (622, 235, 84, 58)


def welcome(display, pid, start, idle, legacy):
    # The first launch shows the moon. With a recent project, 1.2 instead
    # paints the shelf heading and deliberately skips decoding the art.
    box, body = welcome_regions(legacy)

    def moon():
        display.wait(box, lambda a: max(a) > 177 and min(a) < 90)

    moon()
    result = dict(first_art_ms=round((NOW() - start)*1000, 2))
    time.sleep(.7)
    result["home"] = proc_memory(pid)
    result.update(idle_usage(pid, idle))
    transitions = []
    for _ in range(5):
        begin = NOW()
        display.key("e")
        display.wait(body, has_text)
        editor = round((NOW()-begin)*1000, 2)
        time.sleep(.55)
        memory = proc_memory(pid)
        begin = NOW()
        sp.run(["xdotool", "key", "ctrl+shift+w"], check=True)
        if legacy:
            moon()
        else:
            # "Tus historias" starts to the left of the prose column.
            display.wait((359, 338, 54, 73), lambda a: a.translate(INK).count(1) > 100)
        returning = round((NOW()-begin)*1000, 2)
        time.sleep(.5)
        transitions.append(dict(open_ms=editor, editor=memory, return_ms=returning, home=proc_memory(pid)))
    result["transitions"] = transitions
    return result


def run(binary, case, display, idle, cycle, without_spelling=False):
    with tempfile.TemporaryDirectory(prefix="lunita-lab-") as home:
        folder = Path(home)
        planning = case.startswith(("outline-", "cards-"))
        count = int(case.split("-")[1]) if planning or case.startswith("scenes-") else 1
        path = folder/"Test.lun"
        fixture(path, count, inert_mib=64 if case.endswith("-blob") else 0,
                long=case in ("typing", "typing-5hz", "autosave", "writing"), planning=planning)
        legacy = legacy_page(binary)
        if planning or without_spelling or case in ("spelling", "editorial"):
            config = folder / "lunita-studio"
            config.mkdir()
            prefs = dict(recent=[], dark=False, reduced_motion=case in ("spelling", "editorial"),
                         font="serif", size=19 if legacy else 23, spacing=1.65 if legacy else 1.5,
                         typewriter=False, spelling=not without_spelling, autocorrect=(case == "spelling"),
                         backups=True, binder=True, inspector=legacy or planning,
                         left_width=16.5 if legacy else 17., right_width=17.5, scale=1.)
            (config / "preferencias.json").write_text(json.dumps(prefs), encoding="utf-8")
        env = dict(os.environ, HOME=home, XDG_DATA_HOME=home, XDG_CONFIG_HOME=home)
        start = NOW()
        app = sp.Popen([binary] if case == "home" else [binary, path],
                       env=env, start_new_session=True)
        try:
            locate(display, home=case=="home")
            located = NOW()
            pid = window_process(display, app)
            record = dict(case=case, cycle=cycle)
            if without_spelling:
                record["live_spelling"] = False
            if pid != app.pid:
                record["launcher"] = proc_memory(app.pid)
            if case == "home":
                record.update(welcome(display, pid, start, idle, legacy))
            else:
                record["first_text_ms"] = round((located-start)*1000, 2)
                # Let initial spell checking and shader compilation finish before measuring idle.
                time.sleep(2.7 if case == "writing" else .7)
                record["settled"] = proc_memory(pid)
            if case.startswith("paste-"):
                width, total = map(int, case.split("-")[-2:])
                text = manuscript(total, width)
                if total == 50_000:
                    assert len(text) == 264_530
                if case.startswith("paste-warm-"):
                    record.update(repeated_paste(display, path, pid, text))
                else:
                    record.update(paste(display, path, pid, text, case.startswith("paste-crlf-")))
            elif planning:
                record.update(plan(display, path, pid, count, case.startswith("cards-"), legacy))
            elif case == "x11-transfer":
                from slow_clipboard import check
                record.update(check(display, path, verify))
            elif case == "editorial":
                record.update(editorial_workflow(display, path))
            elif case == "spelling":
                record.update(proofreading(display, path))
            elif case == "wake":
                record.update(wake_editor(display, path, pid, legacy, idle))
            elif case == "writing":
                record.update(idle_usage(pid, idle))
                record["settled"] = proc_memory(pid)
                phrase = "al caer la noche los barcos llegan al puerto y vuelven a casa "
                record.update(uninterrupted_typing(display, path, pid, phrase, sample_memory=True))
            elif case == "autosave":
                record.update(uninterrupted_typing(display, path, pid))
            elif case in ("typing", "typing-5hz"):
                record.update(typing(display, path, pid, legacy, paced=case == "typing-5hz"))
            elif case.startswith("scenes-"):
                record.update(idle_usage(pid, idle))
                # Only the story number changes here. Avoid the caret and
                # asynchronous spelling marks on the rest of the line.
                box = (394, 277, 44, 26) if legacy else (417, 231, 54, 30)
                record.update(travel(display, pid, count, box))
            elif case != "home":
                raise ValueError(f"Unknown case: {case}")
            display.key("q")
            if app.wait(timeout=5)!=0:
                raise RuntimeError(f"App exited with {app.returncode}")
            if case == "editorial":
                check_archive(folder)
                record["automatic_backup"] = True
            return record
        finally:
            if app.poll() is None:
                try:
                    os.killpg(app.pid, signal.SIGTERM)
                except ProcessLookupError:
                    pass
                app.wait(timeout=5)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    parser.add_argument("--compare", type=Path, help="alternate with a second release binary")
    parser.add_argument("--comparison-output", type=Path, help="new JSONL file for the second binary")
    parser.add_argument("--runs", type=int, default=3)
    parser.add_argument("--idle", type=int, default=30)
    parser.add_argument("--no-spelling", action="store_true",
                        help="measure the same project with live spelling disabled from launch")
    parser.add_argument("--cases", nargs="+", default=[
        "paste-12-50000", "paste-100-50000", "paste-50000-50000",
        "typing", "scenes-10", "scenes-1000", "scenes-1000-blob",
    ])
    args = parser.parse_args()
    if not os.getenv("LUNITA_PRIVATE_XVFB"):
        parser.error("Use a private 1440x900 Xvfb and set LUNITA_PRIVATE_XVFB=1")
    if bool(args.compare) != bool(args.comparison_output):
        parser.error("Use --compare and --comparison-output together")
    if args.no_spelling and "spelling" in args.cases:
        parser.error("The spelling smoke test needs live spelling")
    display = Display()
    with ExitStack() as stack:
        targets = [(args.executable.resolve(), None)]
        if args.compare:
            other = stack.enter_context(args.comparison_output.open("x", encoding="utf-8"))
            targets.append((args.compare.resolve(), other))
        for i in range(args.runs):
            for case in args.cases:
                for binary, dest in targets:
                    result = run(binary, case, display, args.idle, i+1, args.no_spelling)
                    print(json.dumps(result), file=dest, flush=True)
            targets.reverse()


if __name__ == "__main__":
    main()

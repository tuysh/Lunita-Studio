"""Deterministic X11 INCR transfers on the private display used by measure_linux."""
from contextlib import closing
import json
import os
import sqlite3
import subprocess as sp
from select import select
from threading import Event, Thread
import time

from Xlib import X, Xatom, display, error, protocol

TEXT = "Él señaló la luz. 🌅 Le temblaba la voz.\n" * 23_571
PAYLOAD = TEXT.encode("utf-8")
BLOCK = 65_536


def serve(ready, stop, interrupted, attempts, completed, errors):
    """A slow clipboard owner that can serve only one INCR transfer."""
    screen = display.Display()

    def on_error(problem, request):
        # A timed-out reader may have closed its private request window.
        if not isinstance(problem, error.BadWindow):
            errors.append(problem)

    screen.set_error_handler(on_error)
    try:
        window = screen.screen().root.create_window(0, 0, 1, 1, 0, X.CopyFromParent)
        clip, targets, utf8, incr = [screen.intern_atom(name)
                                      for name in ("CLIPBOARD", "TARGETS", "UTF8_STRING", "INCR")]
        window.set_selection_owner(clip, X.CurrentTime)
        screen.sync()
        ready.set()
        pending = {}
        while not stop.is_set():
            if not screen.pending_events() and not select([screen], [], [], .05)[0]:
                continue
            event = screen.next_event()
            if event.type == X.SelectionRequest:
                requestor, prop = event.requestor, event.property
                if event.target == targets:
                    requestor.change_property(prop, Xatom.ATOM, 32, [targets, utf8])
                elif event.target == utf8:
                    # Like xclip, the source may be waiting for the original
                    # requestor to acknowledge the next block. Do not replay.
                    attempts.append(requestor.id)
                    if len(attempts) > 1:
                        prop = X.NONE
                    else:
                        requestor.change_attributes(event_mask=X.PropertyChangeMask)
                        requestor.change_property(prop, incr, 32, [len(PAYLOAD)])
                        pending[requestor.id] = (prop, 0)
                else:
                    prop = X.NONE
                requestor.send_event(protocol.event.SelectionNotify(
                    time=event.time, requestor=requestor, selection=clip,
                    target=event.target, property=prop))
                screen.flush()
            elif (event.type == X.PropertyNotify and event.state == X.PropertyDelete
                  and event.window.id in pending):
                requestor = event.window
                prop, at = pending[requestor.id]
                if event.atom != prop:
                    continue
                if at == BLOCK:
                    if interrupted:
                        del pending[requestor.id]
                        continue
                    time.sleep(.048)
                chunk = PAYLOAD[at:at+BLOCK]
                requestor.change_property(prop, utf8, 8, chunk)
                if chunk:
                    pending[requestor.id] = (prop, at + len(chunk))
                else:
                    completed.append(requestor.id)
                    del pending[requestor.id]
                screen.flush()
    except Exception as problem:
        errors.append(problem)
    finally:
        screen.close()


def internal_copy(ui, path, verify):
    """Only a local copy may carry Lunita's private style metadata."""
    def key(*keys):
        sp.run(["xdotool", "key", "--delay", "45", *keys], check=True, timeout=8)

    key("ctrl+a", "ctrl+b", "ctrl+c", "ctrl+z")
    for paste, expected in [("ctrl+v", [[9, 18, 1]]), ("ctrl+shift+v", [])]:
        key("ctrl+End", paste, "ctrl+s")
        verify(path, "Original.Original.")
        with closing(sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)) as db:
            marks = db.execute("SELECT marks FROM bodies WHERE id=4").fetchone()[0]
        if json.loads(marks) != expected:
            raise AssertionError(f"Incorrect formatting after {paste}: {marks}")
        ui.key("z")
        ui.key("s")
        verify(path, "Original.")


def external_text(ui, path, verify):
    """xclip may return a type different from the requested UTF8_STRING."""
    with closing(display.Display()) as screen:
        clipboard = screen.intern_atom("CLIPBOARD")
        check_formats(screen, clipboard, ui, path, verify)


def check_formats(screen, clipboard, ui, path, verify):
    for mime, text, encoding in [
        ("text/plain", "La niña miró la luna. 🌙 ", "utf-8"),
        ("text/plain;charset=utf-8", "Llovió. ", "utf-8"),
        ("STRING", "Volvió al café. ", "latin-1"),
    ]:
        previous = screen.get_selection_owner(clipboard)
        source = sp.Popen(["xclip", "-quiet", "-selection", "clipboard", "-target", mime],
                          stdin=sp.PIPE, stderr=sp.DEVNULL)
        try:
            source.stdin.write(text.encode(encoding))
            source.stdin.close()
            # The old owner can still answer immediately after starting xclip.
            deadline = time.monotonic() + 5
            while True:
                owner = screen.get_selection_owner(clipboard)
                if source.poll() is not None or time.monotonic() >= deadline:
                    raise RuntimeError(f"xclip did not acquire the clipboard for {mime}")
                if owner and owner != previous:
                    break
                time.sleep(.01)
            ui.key("Home")
            ui.key("v")
            ui.key("s")
            verify(path, text + "Original.")
            ui.key("z")
            ui.key("s")
            verify(path, "Original.")
        finally:
            if source.poll() is None:
                source.terminate()
            source.wait(timeout=5)


def check(ui, path, verify):
    if os.getenv("LUNITA_PRIVATE_XVFB") != "1":
        raise RuntimeError("Run on a private Xvfb only")
    internal_copy(ui, path, verify)
    external_text(ui, path, verify)
    for interrupted in (False, True):
        ready, stop = Event(), Event()
        attempts, completed, errors = [], [], []
        owner = Thread(target=serve, daemon=True,
                       args=(ready, stop, interrupted, attempts, completed, errors))
        owner.start()
        try:
            if not ready.wait(5):
                raise RuntimeError(f"Clipboard setup failed: {errors}")
            ui.key("Home")
            if interrupted:
                ui.key("a")
            ui.key("v")
            # A keystroke during the delayed block must follow the paste. If
            # the transfer broke, the selection must still be intact instead.
            time.sleep(.02)
            ui.key("x", False)
            ui.key("s")
            verify(path, "x" if interrupted else TEXT + "xOriginal.")
            ui.key("z")
            ui.key("s")
            verify(path, "Original." if interrupted else TEXT + "Original.")
            if not interrupted:
                ui.key("z")
                ui.key("s")
                verify(path, "Original.")
        finally:
            stop.set()
            owner.join(timeout=3)
        if (owner.is_alive() or errors or len(attempts) != 1
                or len(completed) != int(not interrupted)):
            raise RuntimeError(f"Invalid clipboard transfer: {attempts}, {completed}, {errors}")
    return dict(exact=True, undo=True, slow_transfer=True, selection_preserved=True,
                internal_styles=True, external_encodings=True, single_request=True)

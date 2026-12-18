#!/usr/bin/env python3
"""Exercise native Wayland editing inside a disposable headless Cage seat.

Requires a wlroots compositor with virtual keyboard support, wl-clipboard,
wtype and a Vulkan driver. No input is sent to the user's Wayland display.
"""
import argparse
import os
from pathlib import Path
import sqlite3
import subprocess as sp
import tempfile
import time

from package_linux import APP_ID


def wait_for(server, check, description, timeout=15):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if server.poll() is not None:
            raise RuntimeError("Cage exited before " + description)
        value = check()
        if value:
            return value
        time.sleep(.1)
    raise TimeoutError(description)


def run(command, home):
    user_data = Path(os.getenv("XDG_DATA_HOME", Path.home() / ".local/share"))
    installation = os.getenv("FLATPAK_USER_DIR", user_data / "flatpak")
    env = dict(os.environ, HOME=str(home), XDG_RUNTIME_DIR=str(home),
               XDG_DATA_HOME=str(home / "data"), XDG_CONFIG_HOME=str(home / "config"),
               XDG_CACHE_HOME=str(home / "cache"), XDG_SESSION_TYPE="wayland",
               FLATPAK_USER_DIR=str(installation),
               DBUS_SESSION_BUS_ADDRESS=f"unix:path={home}/bus",
               WLR_BACKENDS="headless", WLR_RENDERER="pixman", WLR_LIBINPUT_NO_DEVICES="1",
               APPIMAGE_EXTRACT_AND_RUN="1")
    for variable in ["DISPLAY", "WAYLAND_DISPLAY", "WAYLAND_SOCKET", "SWAYSOCK"]:
        env.pop(variable, None)

    def key(letter):
        sp.run(["wtype", "-M", "ctrl", "-k", letter, "-m", "ctrl"], env=env,
               check=True, timeout=5)

    server = sp.Popen(["cage", "-d", "--", "env", "-u", "DISPLAY", *command],
                      cwd=home, env=env)
    try:
        # Only accept a newly created socket in our private runtime directory.
        def socket():
            return next((p for p in home.glob("wayland-*") if p.is_socket()), None)

        env["WAYLAND_DISPLAY"] = str(wait_for(server, socket, "Wayland socket"))
        time.sleep(1)

        def open_sample():
            path = next((home / "data").glob("lunita-studio/*.lun"), None)
            if path is None:
                key("e")
                time.sleep(.4)
            return path

        path = wait_for(server, open_sample, "opening the sample story")
        time.sleep(.8)

        def text():
            db = sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)
            try:
                return db.execute("SELECT text FROM bodies WHERE id=(SELECT active FROM project)").fetchone()[0]
            finally:
                db.close()

        original = text()
        payload = "Luna mar ñandú café árbol 👩🏽‍🚀🌕\n" * 10_000
        key("End")
        time.sleep(.2)
        clip = sp.Popen(["wl-copy", "--foreground"], stdin=sp.PIPE, env=env)
        try:
            clip.stdin.write(payload.encode("utf-8"))
            clip.stdin.close()
            time.sleep(.35)
            key("v")
            wait_for(server, lambda: text() == original + payload, "exact Unicode autosave")
        finally:
            clip.terminate()
            clip.wait(timeout=5)
        key("z")
        time.sleep(.12)
        key("q")
        if server.wait(timeout=15) != 0 or text() != original:
            raise RuntimeError("Closing did not preserve the original text after undo")
        print(f"Wayland OK. Pasted {len(payload.encode('utf-8'))} bytes, saved, undid and closed.")
    finally:
        if server.poll() is None:
            server.terminate()
            server.wait(timeout=5)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    target = parser.add_mutually_exclusive_group(required=True)
    target.add_argument("binary", type=Path, nargs="?")
    target.add_argument("--flatpak", action="store_true", help="test the installed per-user Flatpak")
    args = parser.parse_args()
    launch = (["dbus-run-session", "--", "flatpak", "run", "--user", APP_ID]
              if args.flatpak else [args.binary.resolve(strict=True)])
    with tempfile.TemporaryDirectory(prefix="lunita-wayland-") as root:
        run(launch, Path(root))

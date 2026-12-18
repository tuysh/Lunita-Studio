#!/usr/bin/env python3
"""Test the installed sandbox against a disposable native project and XDG profile."""
import argparse
import json
import os
from pathlib import Path
import re
import signal
import subprocess as sp
import tempfile
import time
from zipfile import ZipFile

from measure_linux import Display, fixture, locate, verify
from package_linux import APP_ID
from smoke_upgrade import require, state


def edit(display, command, path, env, expected):
    app = sp.Popen([*command, path], env=env, start_new_session=True)
    try:
        locate(display)
        if command[0] == "flatpak":
            windows = sp.check_output(["xdotool", "search", "--onlyvisible", "--class",
                                       f"^{re.escape(APP_ID)}$"], text=True, timeout=5)
            require(str(display.win) in windows.splitlines(), "Unexpected X11 window class")
        time.sleep(.5)
        display.key("Home")
        display.key("x", False)
        display.key("s")
        verify(path, expected)
        display.key("q")
        require(app.wait(timeout=20) == 0, "Lunita failed to close")
    finally:
        if app.poll() is None:
            try:
                os.killpg(app.pid, signal.SIGTERM)
            except ProcessLookupError:
                pass
            app.wait(timeout=5)
    require(state(path)[1] == expected, "Saved text changed on exit")


def trial(home, image, tag):
    documents = home / "Documentos"
    config = home / ".config"
    data = home / ".local/share"
    for folder in (documents, config, data):
        folder.mkdir(parents=True)
    (config / "user-dirs.dirs").write_text('XDG_DOCUMENTS_DIR="$HOME/Documentos"\n')
    user_data = Path(os.getenv("XDG_DATA_HOME", Path.home() / ".local/share"))
    installation = os.getenv("FLATPAK_USER_DIR", user_data / "flatpak")
    env = dict(os.environ, HOME=str(home), XDG_DATA_HOME=str(data), XDG_CONFIG_HOME=str(config),
               XDG_CACHE_HOME=str(home / ".cache"), FLATPAK_USER_DIR=str(installation),
               APPIMAGE_EXTRACT_AND_RUN="1", GPUI_X11_SCALE_FACTOR="1")
    for name in ("WAYLAND_DISPLAY", "WAYLAND_SOCKET"):
        env.pop(name, None)
    display = Display()
    path = documents / "Una tarde de otoño.lun"
    fixture(path, 1)
    edit(display, [image], path, env, "xOriginal.")
    prefs = config / "lunita-studio/preferencias.json"
    settings = json.loads(prefs.read_text())
    # Require a round trip through the same settings file in both editions.
    settings["recent"] = []
    settings["autocorrect"] = True
    prefs.write_text(json.dumps(settings))
    copies = data / "lunita-studio/copias"
    native = set(copies.glob("lunita-*.zip"))
    require(len(native) == 1, "Expected one backup from the native edition")

    app = ["flatpak", "run", "--user", APP_ID]
    version = sp.check_output([*app, "--version"], env=env, text=True, timeout=30).strip()
    require(version == "Lunita Studio " + tag.removeprefix("v"), "Unexpected installed version")
    # Check actual mounts, not just the declared permissions in the bundle.
    private = [folder / "unrelated" for folder in (home, config, data)]
    for file in private:
        file.touch()
    sp.run(["flatpak", "run", "--user", "--command=sh", APP_ID, "-ec",
            'test -f "$1"; shift; for file do test ! -e "$file"; done',
            "check-grants", path, *private], check=True, env=env, timeout=30)
    edit(display, app, path, env, "xxOriginal.")
    updated = json.loads(prefs.read_text())
    require(updated["autocorrect"] and str(path) in updated["recent"], "Lost user settings")
    after = set(copies.glob("lunita-*.zip"))
    require(native < after and len(after) == 2, "Backup history was not shared")
    with ZipFile(next(iter(after - native))) as archive:
        restored = documents / "Recuperada.lun"
        restored.write_bytes(archive.read("historia.lun"))
    require(state(restored) == state(path), "The backup differs from the saved project")
    edit(display, [image], restored, env, "xxxOriginal.")
    print(f"{APP_ID}: AppImage → Flatpak → AppImage, permissions, window, preferences, save and backup OK")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("image", type=Path)
    parser.add_argument("--tag", required=True)
    args = parser.parse_args()
    if os.getenv("LUNITA_PRIVATE_XVFB") != "1":
        parser.error("Use a private 1440x900 Xvfb and set LUNITA_PRIVATE_XVFB=1")
    with tempfile.TemporaryDirectory(prefix="lunita-sandbox-") as tmp:
        trial(Path(tmp), args.image.resolve(), args.tag)

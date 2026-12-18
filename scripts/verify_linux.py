#!/usr/bin/env python3
"""Check the Flatpak and AppImage without installing them on the host."""
import argparse
import configparser
import xml.etree.ElementTree as ET
from concurrent.futures import ThreadPoolExecutor
import os
from pathlib import Path
import re
import subprocess as sp
import tempfile

from package_linux import APP_ID, DIST, NAME, ROOT, checksum, output, scratch_parent


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def smoke(executable, case, tmp, server):
    """Use a new private display, clipboard, HOME and project for each format."""
    env = dict(os.environ, LUNITA_PRIVATE_XVFB="1", XDG_RUNTIME_DIR=str(tmp),
               APPIMAGE_EXTRACT_AND_RUN="1")
    lavapipe = next(Path("/usr/share/vulkan/icd.d").glob("lvp_icd*.json"), None)
    if lavapipe and not env.get("VK_DRIVER_FILES"):
        # Jammy's loader uses the older name. Avoid trying the host GPU first.
        env.update(VK_DRIVER_FILES=str(lavapipe), VK_ICD_FILENAMES=str(lavapipe))
    env.update(GPUI_X11_SCALE_FACTOR="1", PYTHONUNBUFFERED="1", LUNITA_GRAPHICS_LOG="1")
    env.pop("WAYLAND_DISPLAY", None)
    env.pop("WAYLAND_SOCKET", None)
    print(f"Starting {executable.name} on Xvfb for {case}", flush=True)
    sp.run(["xvfb-run", "-n", str(server), "-a", "-e", "/dev/stderr", "-s", "-screen 0 1440x900x24", "python3",
            ROOT / "scripts/measure_linux.py", executable,
            "--runs", "1", "--idle", "0", "--cases", case],
           check=True, timeout=120, env=env)
    print(f"{executable.name}: {case} OK", flush=True)


def unpack_flatpak(tmp, bundle, checkout, version, full_metadata):
    repo = tmp / "repo"
    sp.run(["ostree", f"--repo={repo}", "init", "--mode=bare-user-only"], check=True)
    sp.run(["ostree", f"--repo={repo}", "config", "set", "core.fsync", "false"], check=True)
    sp.run(["flatpak", "build-import-bundle", repo, bundle], check=True)
    ref = f"app/{APP_ID}/x86_64/stable"
    sp.run(["ostree", f"--repo={repo}", "checkout", "--user-mode", ref, checkout], check=True)
    if not full_metadata:
        return
    packaged = configparser.ConfigParser()
    packaged.read(checkout / "metadata")
    declared = configparser.ConfigParser()
    declared.read(ROOT / "packaging/linux/flatpak.ini")
    require(packaged == declared, "Unexpected runtime, command or Flatpak permissions")
    require(packaged["Application"]["name"] == APP_ID and
            packaged["Application"]["command"] == NAME, "Wrong Flatpak application ID or command")
    flat = checkout / "files"
    export = checkout / "export/share"
    for relative in (f"applications/{APP_ID}.desktop", f"mime/packages/{APP_ID}.xml",
                     f"icons/hicolor/scalable/apps/{APP_ID}.svg"):
        require((export / relative).is_file(), f"Missing desktop export: {relative}")
    meta = flat / f"share/metainfo/{APP_ID}.metainfo.xml"
    component = ET.parse(meta).getroot()
    require(component.findtext("id") == APP_ID and
            component.findtext("launchable") == APP_ID + ".desktop" and
            component.find("releases/release").get("version") == version,
            "Flatpak installer metadata mismatch")


def unpack_appimage(tmp, image, app, wanted, full_metadata):
    require(output(image, "--appimage-extract-and-run", "--version", cwd=tmp) == wanted,
            "AppImage runtime failed")
    if not full_metadata:
        return
    sp.run([image, "--appimage-extract"], cwd=tmp, check=True, stdout=sp.DEVNULL)
    require(output(app / "AppRun", "--version", cwd=tmp) == wanted, "Broken AppRun")
    # A runner with native XKB would otherwise pass even if a fallback
    # library were accidentally omitted from the AppImage.
    for soname in ("libxkbcommon.so.0", "libxkbcommon-x11.so.0", "libxcb-xkb.so.1"):
        library = app / "usr/lib" / soname
        require(library.is_file() and library.stat().st_size > 0, f"Missing {soname}")
    env = dict(os.environ, LD_LIBRARY_PATH=str(app / "usr/lib"))
    fallback = sp.check_output([app / "AppRun", "--version"], env=env, cwd=tmp, text=True)
    require(fallback.strip() == wanted, "Bundled XKB failed to load")
    require((app / ".DirIcon").is_file(), "Missing AppImage icon")
    sp.run(["desktop-file-validate", app / f"{APP_ID}.desktop"], check=True)


def verify(directory, tag, graphical, reference=None, jobs=1, fast_smoke=False):
    require(re.fullmatch(r"v\d+\.\d+\.\d+", tag), f"Expected a release tag, got {tag!r}")
    version = tag[1:]
    bundle = directory / f"Lunita-Studio-{version}-x86_64.flatpak"
    image = directory / f"Lunita-Studio-{version}-x86_64.AppImage"
    expected = [f"{checksum(p)}  {p.name}" for p in (bundle, image)]
    require((directory / "SHA256SUMS").read_text().splitlines() == expected,
            "SHA256SUMS must match both packages")
    wanted = f"Lunita Studio {version}"
    if reference is None:
        reference = checksum(Path(os.getenv("CARGO_TARGET_DIR", ROOT / "target")) / "release" / NAME)
    require(re.fullmatch(r"[0-9a-f]{64}", reference), "Invalid executable SHA-256")
    full_metadata = not (fast_smoke and graphical)
    with tempfile.TemporaryDirectory(prefix="lunita-verify-", dir=scratch_parent()) as tmp:
        tmp = Path(tmp)
        checkout, app = tmp / "flatpak", tmp / "squashfs-root"
        with ThreadPoolExecutor(max_workers=2) as pool:
            f_flat = pool.submit(unpack_flatpak, tmp, bundle, checkout, version, full_metadata)
            f_app = pool.submit(unpack_appimage, tmp, image, app, wanted, full_metadata)
            f_flat.result()
            f_app.result()
        flat = checkout / "files"
        bases = [flat, app / "usr"] if full_metadata else [flat]
        for base in bases:
            exe = base / "bin" / NAME
            require(reference == checksum(exe), f"Unexpected binary in {base.parent.name}")
            require(output(exe, "--version") == wanted, f"Wrong executable version in {base.parent.name}")
            if full_metadata:
                share = base / "share"
                for path in [share / "doc" / NAME / "copyright",
                             share / "icons/hicolor/scalable/apps" / f"{APP_ID}.svg",
                             share / "mime/packages" / f"{APP_ID}.xml"]:
                    require(path.is_file() and path.stat().st_size, f"Missing {path}")
                notices = (share / "doc" / NAME / "copyright").read_text(encoding="utf-8")
                require("RLA-ES 2.9" in notices and "spellbook 0.4.2" in notices
                        and "Mozilla Public License Version 2.0" in notices,
                        f"Missing Spanish proofreader notices in {base.parent.name}")
                desktop = share / "applications" / f"{APP_ID}.desktop"
                sp.run(["desktop-file-validate", desktop], check=True)
                lines = desktop.read_text().splitlines()
                require(all(line in lines for line in (f"Icon={APP_ID}", f"StartupWMClass={APP_ID}",
                        f"Exec={NAME} %f", "MimeType=application/x-lunita-studio;")),
                        "Incorrect desktop identity or .lun association")
                sp.run(["update-mime-database", share / "mime"], check=True,
                       env=dict(os.environ, XDG_DATA_HOME=str(share)))
            print(f"{base.parent.name}: {wanted} SHA-256 {reference}", flush=True)
        if graphical:
            payload = flat / "bin" / NAME
            # Start longer cases first. Keep X11, clipboard and runtime sockets private.
            cases = [(payload, "home"), (payload, "editorial"), (payload, "x11-transfer"),
                     (image, "typing"), (image, "spelling"), (payload, "paste-12-50000")]
            with ThreadPoolExecutor(max_workers=jobs) as pool:
                futures = []
                for i, (exe, case) in enumerate(cases):
                    runtime = tmp / case
                    runtime.mkdir(mode=0o700)
                    futures.append(pool.submit(smoke, exe, case, runtime, 99 + 10 * i))
                for future in futures:
                    future.result()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, default=DIST)
    parser.add_argument("--tag", required=True)
    parser.add_argument("--smoke", action="store_true", help="launch all formats on private Xvfb displays")
    parser.add_argument("--fast-smoke", action="store_true",
                        help="verify SHA-256 hashes and launch Xvfb without repeating static desktop checks")
    parser.add_argument("--smoke-jobs", type=int, choices=range(1, 7), default=1,
                        help="number of independent Xvfb displays to run at once")
    parser.add_argument("--reference-sha256", help="compiled executable hash from a separate build job")
    args = parser.parse_args()
    verify(args.output.resolve(), args.tag, args.smoke, args.reference_sha256,
           args.smoke_jobs, args.fast_smoke)

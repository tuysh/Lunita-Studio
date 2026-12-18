#!/usr/bin/env python3
"""Check the exact three release packages without installing them on the host."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import os
from pathlib import Path
import re
import subprocess as sp
import tempfile

from package_linux import APP_ID, DIST, NAME, ROOT, checksum, output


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


def verify(directory, tag, graphical, reference=None, jobs=1):
    require(re.fullmatch(r"v\d+\.\d+\.\d+", tag), f"Expected a release tag, got {tag!r}")
    version = tag[1:]
    deb = directory / f"{NAME}_{version}_amd64.deb"
    rpm = directory / f"{NAME}-{version}-1.x86_64.rpm"
    image = directory / f"Lunita-Studio-{version}-x86_64.AppImage"
    expected = [f"{checksum(p)}  {p.name}" for p in (deb, rpm, image)]
    require((directory / "SHA256SUMS").read_text().splitlines() == expected,
            "SHA256SUMS must match all three packages")
    wanted = f"Lunita Studio {version}"
    with tempfile.TemporaryDirectory(prefix="lunita-verify-") as tmp:
        tmp = Path(tmp)
        debroot, rpmroot, app = tmp / "deb", tmp / "rpm", tmp / "squashfs-root"
        require(output("dpkg-deb", "-f", deb, "Version") == version, "Wrong DEB version")
        require(output("dpkg-deb", "-f", deb, "Architecture") == "amd64", "Wrong DEB architecture")
        deb_deps = output("dpkg-deb", "-f", deb, "Depends")
        require(all(dep in deb_deps for dep in ("libc6", "libxkbcommon-x11-0", "libvulkan1", "libegl1")),
                "DEB is missing native requirements")
        sp.run(["dpkg-deb", "-x", deb, debroot], check=True)
        rpm_info = ["rpm", "--dbpath", tmp / "rpmdb", "-qp"]
        require(output(*rpm_info, "--qf", "%{VERSION}.%{ARCH}", rpm) == version + ".x86_64",
                "Wrong RPM version or architecture")
        deps = output(*rpm_info, "--requires", rpm)
        require(all(dep in deps for dep in ("libc.so.6", "libxkbcommon-x11", "libvulkan.so.1", "libEGL.so.1")),
                "RPM is missing native requirements")
        rpmroot.mkdir()
        with sp.Popen(["rpm2cpio", rpm], stdout=sp.PIPE) as stream:
            sp.run(["cpio", "-idm", "--no-absolute-filenames", "--quiet"],
                   cwd=rpmroot, stdin=stream.stdout, check=True)
            require(stream.wait() == 0, "rpm2cpio failed")
        require(output(image, "--appimage-extract-and-run", "--version", cwd=tmp) == wanted,
                "AppImage runtime failed")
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
        if reference is None:
            reference = checksum(Path(os.getenv("CARGO_TARGET_DIR", ROOT / "target")) / "release" / NAME)
        require(re.fullmatch(r"[0-9a-f]{64}", reference), "Invalid executable SHA-256")
        for base in [debroot, rpmroot, app]:
            exe = base / "usr/bin" / NAME
            require(reference == checksum(exe), f"Unexpected binary in {base.name}")
            require(output(exe, "--version") == wanted, f"Wrong executable version in {base.name}")
            share = base / "usr/share"
            for path in [share / "doc" / NAME / "copyright",
                         share / "icons/hicolor/scalable/apps" / f"{APP_ID}.svg",
                         share / "mime/packages" / f"{APP_ID}.xml"]:
                require(path.is_file() and path.stat().st_size, f"Missing {path}")
            notices = (share / "doc" / NAME / "copyright").read_text(encoding="utf-8")
            require("RLA-ES 2.9" in notices and "spellbook 0.4.2" in notices
                    and "Mozilla Public License Version 2.0" in notices,
                    f"Missing Spanish proofreader notices in {base.name}")
            sp.run(["desktop-file-validate", share / "applications" / f"{APP_ID}.desktop"], check=True)
            sp.run(["update-mime-database", share / "mime"], check=True,
                   env=dict(os.environ, XDG_DATA_HOME=str(share)))
            print(f"{base.name}: {wanted} SHA-256 {reference}", flush=True)
        if graphical:
            debexe, rpmexe = (base / "usr/bin" / NAME for base in (debroot, rpmroot))
            # Start longer cases first. Keep X11, clipboard and runtime sockets private.
            cases = [(debexe, "home"), (debexe, "editorial"), (rpmexe, "x11-transfer"),
                     (image, "typing"), (image, "spelling"), (rpmexe, "paste-12-50000")]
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
    parser.add_argument("--smoke-jobs", type=int, choices=range(1, 7), default=1,
                        help="number of independent Xvfb displays to run at once")
    parser.add_argument("--reference-sha256", help="compiled executable hash from a separate build job")
    args = parser.parse_args()
    verify(args.output.resolve(), args.tag, args.smoke, args.reference_sha256, args.smoke_jobs)

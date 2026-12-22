#!/usr/bin/env python3
"""Package a native release. Use --release for Flatpak, AppImage and SHA256SUMS."""
import argparse
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timezone
import gzip
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tarfile
import tempfile
from time import monotonic
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
NAME = "lunita-studio"
APP_ID = "me.lunita.Studio"
ART = ROOT / "crates/ui/assets"
LINUX = ROOT / "packaging/linux"
DIST = ROOT / "dist"


def output(*command, cwd=ROOT):
    return subprocess.check_output(command, cwd=cwd, text=True).strip()


def build_linux(meta):
    """Apply Lunita's X11 frame scheduling change only to this Linux build."""
    backend = next(p for p in meta["packages"] if p["name"] == "gpui_platform_linux")
    if backend["version"] != "0.3.0":
        raise RuntimeError("Review the X11 frame patch before updating GPUI")
    patch = LINUX / "gpui-0.3.0-x11.patch"
    # Cargo's path override keeps the locked dependency graph and the original
    # license inventory. Never modify the shared registry or the user's config.
    with tempfile.TemporaryDirectory(prefix="lunita-gpui-") as tmp:
        local = Path(tmp) / "gpui_platform_linux"
        shutil.copytree(Path(backend["manifest_path"]).parent, local)
        subprocess.run(["patch", "--batch", "--fuzz=0", "-p1", "-i", patch],
                       cwd=local, check=True)
        paths = "paths=" + json.dumps([str(local)], ensure_ascii=False)
        subprocess.run(["cargo", "build", "--release", "--locked", "-p", NAME,
                        "--config", paths], cwd=ROOT, check=True)
    return Path(meta["target_directory"]) / "release" / NAME


def notices(meta, path):
    """Group the actual dependency notices by content, never by file name."""
    packages = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    pending = [next(key for key, pkg in packages.items() if pkg["name"] == NAME)]
    used = set()
    while pending:
        key = pending.pop()
        if key in used:
            continue
        used.add(key)
        for dep in nodes[key]["deps"]:
            if any(d["kind"] is None for d in dep["dep_kinds"]):
                pending.append(dep["pkg"])

    texts = {}
    inventory = []
    for key in sorted(used):
        pkg = packages[key]
        if not pkg["source"]:
            continue
        root = Path(pkg["manifest_path"]).parent
        credits = [f"{pkg['name']} {pkg['version']}   {pkg['license'] or 'see package'}",
                   ", ".join(pkg["authors"]),
                   f"https://crates.io/crates/{pkg['name']}/{pkg['version']}"]
        inventory.append("\n".join(v for v in credits if v))
        files = {f for f in root.iterdir() if f.is_file() and f.name.lower().startswith(
            ("license", "licence", "copying", "notice", "unlicense", "copyright"))}
        if pkg.get("license_file"):
            files.add(root / pkg["license_file"])
        for f in sorted(files):
            text = f.read_text(errors="replace").strip()
            if text:
                texts.setdefault(text, []).append(f"{pkg['name']} {pkg['version']} ({f.name})")
    for font in ("inter", "source-serif"):
        texts[(ART / font / "OFL.txt").read_text().strip()] = [font]
    texts[(ART / "LICENSE-LUCIDE").read_text().strip()] = ["Lucide"]
    spanish = ROOT / "crates/proofreading/assets"
    inventory.append("RLA-ES 2.9 · es.aff y es.dic · MPL-2.0 (opción MPL-1.1 o posterior)\n"
                     "Santiago Bosio y colaboradores\n"
                     "https://github.com/sbosio/rla-es/tree/v2.9\n"
                     "https://github.com/sbosio/rla-es/releases/download/v2.9/es.oxt\n"
                     "Los identificadores internos de siete afijos se adaptan en memoria.\n"
                     "La licencia MPL 2.0 figura también con Spellbook.\n"
                     + (spanish / "README.txt").read_text(encoding="utf-8").strip())
    with path.open("w", encoding="utf-8") as doc:
        print("Lunita Studio · Componentes externos", file=doc)
        print("Las fuentes de cada dependencia están en la versión enlazada en crates.io.", file=doc)
        print("Los textos de licencia adjuntos se extraen de los paquetes publicados.", file=doc)
        print("\n\n".join([""] + sorted(inventory)), file=doc)
        for text, sources in texts.items():
            print("\n\n" + "=" * 72 + "\n" + "\n".join(sources) + "\n\n" + text, file=doc)


def archive(files, destination, stamp):
    launcher = files / "Iniciar.sh"
    shutil.copyfile(LINUX / "AppRun", launcher)
    launcher.chmod(0o755)

    def normalize(info):
        info.uid = info.gid = 0
        info.uname = info.gname = "root"
        info.mtime = stamp
        return info

    with destination.open("wb") as out, gzip.GzipFile(
        filename="", mode="wb", fileobj=out, mtime=stamp
    ) as zipped, tarfile.open(fileobj=zipped, mode="w") as tar:
        tar.add(files, arcname=files.name, filter=normalize)


def install_tree(root, files):
    targets = {
        files / NAME: f"bin/{NAME}",
        files / "LEEME.md": f"share/doc/{NAME}/LEEME.md",
        files / "TERCEROS.txt": f"share/doc/{NAME}/copyright",
        ART / "lunita.svg": f"share/icons/hicolor/scalable/apps/{APP_ID}.svg",
        LINUX / f"{APP_ID}.desktop": f"share/applications/{APP_ID}.desktop",
        LINUX / f"{APP_ID}.thumbnailer": f"share/thumbnailers/{APP_ID}.thumbnailer",
        LINUX / f"{APP_ID}.xml": f"share/mime/packages/{APP_ID}.xml",
    }
    for source, relative in targets.items():
        dest = root / "usr" / relative
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source, dest)
        dest.chmod(0o755 if source == files / NAME else 0o644)
    for item in [root, *root.rglob("*")]:
        if item.is_dir():
            item.chmod(0o755)
    desktop = root / "usr/share/applications" / f"{APP_ID}.desktop"
    subprocess.run(["desktop-file-validate", desktop], check=True)


def debian(tmp, tree, dest, version, stamp):
    arch = output("dpkg", "--print-architecture")
    package = dest / f"{NAME}_{version}_{arch}.deb"
    root = tmp / "debian" / NAME
    shutil.copytree(tree, root)
    control = root / "DEBIAN"
    control.mkdir()
    control.chmod(0o755)
    (tmp / "debian/control").touch()
    deps = output("dpkg-shlibdeps", "-O", "-e" + str(root / "usr/bin" / NAME), cwd=tmp)
    deps = deps.removeprefix("shlibs:Depends=")
    installed = sum((p.stat().st_size + 1023) // 1024 for p in root.rglob("*") if p.is_file())
    (control / "control").write_text(f"""Package: {NAME}
Version: {version}
Section: editors
Priority: optional
Architecture: {arch}
Maintainer: Lunita Studio <lunita-studio@localhost>
Homepage: https://github.com/tuysh/Lunita-Studio
Installed-Size: {installed}
Depends: {deps}, libvulkan1, libegl1, libfontconfig1
Recommends: xdg-desktop-portal, vulkan-icd, libegl-mesa0, libgl1-mesa-dri, fonts-dejavu-core
Description: Editor de escritorio para organizar y escribir historias
 Proyectos locales .lun con escenas, fichas, esquema e instantáneas.
""", encoding="utf-8")
    (control / "control").chmod(0o644)
    subprocess.run(["dpkg-deb", "--root-owner-group", "--build", root, package],
                   check=True, env=dict(os.environ, SOURCE_DATE_EPOCH=str(stamp)))
    return package


def rpm(tmp, tree, dest, version, stamp):
    top = tmp / "rpmbuild"
    definitions = {
        "_topdir": str(top),
        "_tmppath": str(tmp),
        "_dbpath": str(tmp / "rpmdb"),
        "_sourcedir": str(tree),
        "lunita_version": version,
        "use_source_date_epoch_as_buildtime": 1,
        "clamp_mtime_to_source_date_epoch": 1,
        "_buildhost": "lunita-studio",
    }
    command = ["rpmbuild", "-bb"]
    for key, value in definitions.items():
        command.extend(["--define", f"{key} {value}"])
    subprocess.run([*command, LINUX / f"{NAME}.spec"], check=True, cwd=tmp,
                   env=dict(os.environ, SOURCE_DATE_EPOCH=str(stamp)))
    filename = f"{NAME}-{version}-1.x86_64.rpm"
    shutil.copyfile(top / "RPMS/x86_64" / filename, dest / filename)
    return dest / filename


def checked_tool(tmp, name, url, digest):
    """Allow an offline path, but require identical bytes before executing anything."""
    source = os.getenv(name)
    path = Path(source).resolve() if source else tmp / name
    cache = os.getenv("LUNITA_APPIMAGE_CACHE")
    cached = Path(cache) / name if cache and not source else None
    hit = cached and cached.is_file() and checksum(cached) == digest
    if not source:
        if hit:
            shutil.copyfile(cached, path)
            print(f"{name}: using verified cache", flush=True)
        else:
            subprocess.run(["curl", "--fail", "--silent", "--show-error", "--location",
                            "--proto", "=https", "--retry", "3", "--retry-all-errors",
                            "--connect-timeout", "15", "--max-time", "120",
                            "--output", path, url], check=True)
    if checksum(path) != digest:
        raise RuntimeError(f"Unexpected SHA-256 for {name}. Refusing to package {path}")
    if cached and not hit:
        cached.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(path, cached)
    if not source:
        path.chmod(0o755)
    return path


def appimage(tmp, tree, dest, version, stamp):
    # Pinned releases, including the runtime that appimagetool normally fetches.
    tool = checked_tool(tmp, "APPIMAGETOOL",
                        "https://github.com/AppImage/appimagetool/releases/download/"
                        "1.9.1/appimagetool-x86_64.AppImage",
                        "ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0")
    runtime = checked_tool(tmp, "APPIMAGE_RUNTIME",
                           "https://github.com/AppImage/type2-runtime/releases/download/"
                           "20251108/runtime-x86_64",
                           "2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d")
    app = tmp / "Lunita.AppDir"
    shutil.copytree(tree, app)
    desktop = (LINUX / f"{APP_ID}.desktop").read_text().replace(f"TryExec={NAME}\n", "")
    (app / f"{APP_ID}.desktop").write_text(desktop)
    (app / f"{APP_ID}.svg").symlink_to(f"usr/share/icons/hicolor/scalable/apps/{APP_ID}.svg")
    (app / ".DirIcon").symlink_to(f"{APP_ID}.svg")
    shutil.copyfile(LINUX / "AppRun", app / "AppRun")
    (app / "AppRun").chmod(0o755)
    # Include optional XKB libraries, keeping the host's graphics stack and glibc.
    lib = app / "usr/lib"
    lib.mkdir()
    docs = app / "usr/share/doc" / NAME
    shutil.copyfile(LINUX / "LICENSE-AppImage-runtime", docs / "LICENSE-AppImage-runtime")
    for soname, package in (("libxkbcommon.so.0", "libxkbcommon0"),
                            ("libxkbcommon-x11.so.0", "libxkbcommon-x11-0"),
                            ("libxcb-xkb.so.1", "libxcb-xkb1")):
        paths = output("dpkg-query", "-L", package).splitlines()
        source = next(Path(p) for p in paths if p.endswith("/" + soname))
        shutil.copyfile(source, lib / soname)
        shutil.copyfile(Path("/usr/share/doc") / package / "copyright", docs / f"LICENSE-{package}")
    for file in app.rglob("*"):
        if not file.is_symlink() and not os.access(file, os.X_OK):
            file.chmod(0o644)
    lib.chmod(0o755)
    package = dest / f"Lunita-Studio-{version}-x86_64.AppImage"
    env = dict(os.environ, ARCH="x86_64", VERSION=version, SOURCE_DATE_EPOCH=str(stamp))
    subprocess.run([tool, "--appimage-extract-and-run", "--no-appstream",
                    "--runtime-file", runtime, app, package], env=env, cwd=tmp, check=True)
    package.chmod(0o755)
    return package


def appstream(share, version, stamp):
    """Supply metadata for both /app and the installer preview in the bundle."""
    source = LINUX / f"{APP_ID}.metainfo.xml"
    component = ET.parse(source).getroot()
    if component.findtext("id") != APP_ID:
        raise ValueError("AppStream ID does not match the desktop ID")
    releases = ET.SubElement(component, "releases")
    date = datetime.fromtimestamp(stamp, timezone.utc).date().isoformat()
    ET.SubElement(releases, "release", version=version, date=date)
    meta = share / "metainfo" / source.name
    meta.parent.mkdir()
    ET.ElementTree(component).write(meta, encoding="utf-8", xml_declaration=True)
    subprocess.run(["appstreamcli", "validate", "--no-net", meta], check=True)

    info = share / "app-info"
    catalog = ET.Element("components", origin="flatpak", version="0.15")
    catalog.append(component)
    for size in ("64", "128"):
        icons = info / "icons" / "flatpak" / f"{size}x{size}"
        icons.mkdir(parents=True)
        png = f"{APP_ID}.png"
        subprocess.run(["rsvg-convert", "-w", size, "-h", size, "-o", icons / png,
                        ART / "lunita.svg"], check=True)
        ET.SubElement(component, "icon", type="cached", width=size, height=size).text = png
    xmls = info / "xmls"
    xmls.mkdir()
    (xmls / f"{APP_ID}.xml.gz").write_bytes(
        gzip.compress(ET.tostring(catalog, encoding="utf-8", xml_declaration=True), mtime=stamp)
    )


def flatpak(tmp, tree, dest, version, stamp):
    # Bundle the same tested ELF as AppImage. The runtime is resolved at
    # installation, so packaging needs neither a second Rust build nor the SDK.
    app, repo = tmp / "app", tmp / "repo"
    shutil.copytree(tree / "usr", app / "files")
    shutil.copyfile(LINUX / "flatpak.ini", app / "metadata")
    share = app / "files/share"
    desktop = share / "applications" / f"{APP_ID}.desktop"
    desktop.write_text(desktop.read_text().replace(f"TryExec={NAME}\n", ""))
    appstream(share, version, stamp)
    for path in app.rglob("*"):
        path.chmod(0o755 if path.is_dir() or path.name == NAME else 0o644)
    subprocess.run(["flatpak", "build-finish", "--no-inherit-permissions",
                    f"--command={NAME}", app], check=True)
    # This repository lives only until build-bundle finishes. Publishing a
    # repository summary or compressing each file twice just slows the bundle.
    start = monotonic()
    subprocess.run(["ostree", f"--repo={repo}", "init", "--mode=bare-user-only"], check=True)
    timestamp = datetime.fromtimestamp(stamp, timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    subprocess.run(["flatpak", "build-export", "--no-update-summary", "--disable-fsync",
                    f"--timestamp={timestamp}", repo, app, "stable"], check=True)
    print(f"Flatpak export: {monotonic() - start:.2f}s", flush=True)
    start = monotonic()
    package = dest / f"Lunita-Studio-{version}-x86_64.flatpak"
    subprocess.run(["flatpak", "build-bundle",
                    "--runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo",
                    repo, package, APP_ID, "stable"], check=True)
    print(f"Flatpak bundle: {monotonic() - start:.2f}s", flush=True)
    return package


def checksum(path):
    value = sha256()
    with path.open("rb") as file:
        for chunk in iter(lambda: file.read(1024 * 1024), b""):
            value.update(chunk)
    return value.hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--deb", action="store_true", help="also produce a Debian package")
    parser.add_argument("--rpm", action="store_true", help="also produce an RPM")
    parser.add_argument("--appimage", action="store_true", help="also produce an AppImage")
    parser.add_argument("--build-only", action="store_true", help="build the Linux executable without packaging")
    parser.add_argument("--flatpak", action="store_true", help="also produce a Flatpak bundle")
    parser.add_argument("--release", action="store_true", help="only Flatpak, AppImage and hashes")
    parser.add_argument("--jobs", type=int, choices=(1, 2, 3), default=1,
                        help="number of package formats to build in parallel")
    parser.add_argument("--tag", help="require an exact vMAJOR.MINOR.PATCH match with Cargo")
    parser.add_argument("--output", type=Path, default=DIST)
    args = parser.parse_args()
    if args.build_only and (args.release or args.deb or args.rpm or args.appimage or args.flatpak):
        parser.error("--build-only cannot be combined with a package format")
    if args.release and (args.deb or args.rpm):
        parser.error("Use --deb or --rpm without --release for local builds")
    host = output("rustc", "--print", "host-tuple")
    if not host.endswith("-linux-gnu"):
        parser.error("Run on a native Linux GNU target")
    if (args.release or args.rpm or args.appimage or args.flatpak) and host != "x86_64-unknown-linux-gnu":
        parser.error("Flatpak, AppImage and the RPM specification require x86_64 GNU/Linux")
    meta = json.loads(output("cargo", "metadata", "--format-version", "1", "--locked",
                             "--filter-platform", host))
    members = [p for p in meta["packages"] if p["id"] in meta["workspace_members"]]
    version = next(p["version"] for p in members if p["name"] == NAME)
    if not re.fullmatch(r"\d+\.\d+\.\d+", version) or any(p["version"] != version for p in members):
        parser.error("All Lunita crates must share the same stable release version")
    if args.tag is not None and args.tag != "v" + version:
        parser.error(f"Expected v{version} from Cargo, got {args.tag!r}")
    binary = build_linux(meta)
    if output(binary, "--version") != f"Lunita Studio {version}":
        raise RuntimeError("Wrong binary version")
    if args.build_only:
        print(binary)
        return
    stamp = int(os.environ.get("SOURCE_DATE_EPOCH", 0))
    if not stamp and (ROOT / ".git").exists():
        stamp = int(output("git", "log", "-1", "--format=%ct"))
    dest = args.output.resolve()
    dest.mkdir(exist_ok=True, parents=True)
    artifacts = []
    with tempfile.TemporaryDirectory(prefix="lunita-package-") as tmp:
        tmp = Path(tmp)
        name = f"{NAME}-{version}-linux-{host.split('-')[0]}"
        files = tmp / name
        files.mkdir()
        files.chmod(0o755)
        shutil.copyfile(binary, files / NAME)
        (files / NAME).chmod(0o755)
        shutil.copyfile(LINUX / "LEEME.md", files / "LEEME.md")
        notices(meta, files / "TERCEROS.txt")
        for doc in (files / "TERCEROS.txt", files / "LEEME.md"):
            doc.chmod(0o644)
        if not args.release:
            artifacts.append(dest / f"{name}.tar.gz")
            archive(files, artifacts[0], stamp)
        formats = [(flatpak, args.release or args.flatpak), (appimage, args.release or args.appimage),
                   (debian, args.deb), (rpm, args.rpm)]
        if any(enabled for _, enabled in formats):
            tree = tmp / "tree"
            install_tree(tree, files)
            # Builders only read the common tree. Collect in SHA256SUMS order.
            with ThreadPoolExecutor(max_workers=args.jobs) as pool:
                builds = []
                for build, enabled in formats:
                    if enabled:
                        work = tmp / build.__name__
                        work.mkdir()
                        builds.append(pool.submit(build, work, tree, dest, version, stamp))
                artifacts.extend(job.result() for job in builds)
    with (dest / "SHA256SUMS").open("w", encoding="utf-8") as checksums:
        for path in artifacts:
            path.chmod(0o755 if path.suffix == ".AppImage" else 0o644)
            print(checksum(path), path.name, sep="  ", file=checksums)
            print(path)
    (dest / "SHA256SUMS").chmod(0o644)


if __name__ == "__main__":
    main()

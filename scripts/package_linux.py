#!/usr/bin/env python3
"""Build a portable archive and, optionally, a native Debian package. No installation."""
import argparse
import gzip
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import tarfile
import tempfile

ROOT = Path(__file__).resolve().parents[1]
NAME = "lunita-studio"
APP_ID = "io.github.tuysh.LunitaStudio"
ART = ROOT / "crates/ui/assets"
LINUX = ROOT / "packaging/linux"
DIST = ROOT / "dist"


def output(*command, cwd=ROOT):
    return subprocess.check_output(command, cwd=cwd, text=True).strip()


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
    with path.open("w", encoding="utf-8") as doc:
        print("Lunita Studio · Componentes externos", file=doc)
        print("Las fuentes de cada dependencia están en la versión enlazada en crates.io.", file=doc)
        print("Los textos de licencia adjuntos se extraen de los paquetes publicados.", file=doc)
        print("\n\n".join([""] + sorted(inventory)), file=doc)
        for text, sources in texts.items():
            print("\n\n" + "=" * 72 + "\n" + "\n".join(sources) + "\n\n" + text, file=doc)


def archive(files, destination, stamp):
    def normalize(info):
        info.uid = info.gid = 0
        info.uname = info.gname = "root"
        info.mtime = stamp
        return info

    with destination.open("wb") as out, gzip.GzipFile(
        filename="", mode="wb", fileobj=out, mtime=stamp
    ) as zipped, tarfile.open(fileobj=zipped, mode="w") as tar:
        tar.add(files, arcname=files.name, filter=normalize)


def debian(tmp, files, version, stamp):
    arch = output("dpkg", "--print-architecture")
    dest = DIST / f"{NAME}_{version}_{arch}.deb"
    root = tmp / "debian" / NAME
    folders = (root / d for d in ["usr/bin", "usr/share/doc/" + NAME,
                                  "usr/share/applications", "usr/share/mime/packages",
                                  "usr/share/icons/hicolor/scalable/apps", "DEBIAN"])
    binary, docs, apps, mime, icons, control = folders
    for d in (binary, docs, apps, mime, icons, control):
        d.mkdir(parents=True)
    shutil.copy2(files / NAME, binary)
    shutil.copy2(files / "LEEME.md", docs)
    shutil.copy2(files / "TERCEROS.txt", docs / "copyright")
    shutil.copyfile(ART / "lunita.svg", icons / f"{APP_ID}.svg")
    for ext, folder in (("desktop", apps), ("xml", mime)):
        shutil.copyfile(LINUX / f"{APP_ID}.{ext}", folder / f"{APP_ID}.{ext}")
    if shutil.which("desktop-file-validate"):
        subprocess.run(["desktop-file-validate", apps / f"{APP_ID}.desktop"], check=True)
    (tmp / "debian/control").touch()
    deps = output("dpkg-shlibdeps", "-O", "-e" + str(binary / NAME), cwd=tmp)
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
Depends: {deps}, libvulkan1, libfontconfig1
Recommends: xdg-desktop-portal, vulkan-icd, fonts-dejavu-core
Description: Editor de escritorio para organizar y escribir historias
 Proyectos locales .lun con escenas, fichas, esquema e instantáneas.
""", encoding="utf-8")
    for item in [root, *root.rglob("*")]:
        item.chmod(0o755 if item.is_dir() or item == binary / NAME else 0o644)
    env = dict(os.environ, SOURCE_DATE_EPOCH=str(stamp))
    subprocess.run(["dpkg-deb", "--root-owner-group", "--build", root, dest],
                   check=True, env=env)
    return dest


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--deb", action="store_true", help="also produce a .deb using dpkg-dev")
    args = parser.parse_args()
    host = output("rustc", "--print", "host-tuple")
    if not host.endswith("-linux-gnu"):
        parser.error("Run on a native Linux GNU target")
    meta = json.loads(output("cargo", "metadata", "--format-version", "1", "--locked",
                             "--filter-platform", host))
    pkg = next(p for p in meta["packages"] if p["name"] == NAME)
    version = pkg["version"]
    stamp = int(os.environ.get("SOURCE_DATE_EPOCH", 0))
    if not stamp and (ROOT / ".git").exists():
        stamp = int(output("git", "log", "-1", "--format=%ct"))
    subprocess.run(["cargo", "build", "--release", "--locked", "-p", NAME],
                   cwd=ROOT, check=True)
    binary = Path(meta["target_directory"]) / "release" / NAME
    if output(binary, "--version") != f"Lunita Studio {version}":
        raise RuntimeError("Wrong binary version")
    name = f"{NAME}-{version}-linux-{host.split('-')[0]}"
    DIST.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="lunita-package-") as tmp:
        files = Path(tmp) / name
        files.mkdir()
        files.chmod(0o755)
        shutil.copyfile(binary, files / NAME)
        (files / NAME).chmod(0o755)
        shutil.copyfile(LINUX / "LEEME.md", files / "LEEME.md")
        notices(meta, files / "TERCEROS.txt")
        for doc in (files / "TERCEROS.txt", files / "LEEME.md"):
            doc.chmod(0o644)
        artifacts = [DIST / f"{name}.tar.gz"]
        archive(files, artifacts[0], stamp)
        if args.deb:
            artifacts.append(debian(Path(tmp), files, version, stamp))
    with (DIST / "SHA256SUMS").open("w", encoding="utf-8") as checksums:
        for path in artifacts:
            print(sha256(path.read_bytes()).hexdigest(), path.name, sep="  ", file=checksums)
            print(path)


if __name__ == "__main__":
    main()

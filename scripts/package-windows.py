"""Package existing x64 Windows release binaries with their notices and checksum."""
import argparse
import hashlib
import json
import shutil
import subprocess
import zipfile
from pathlib import Path


REPO = Path(__file__).resolve().parents[1]
APP = REPO / "apps/desktop"
SCRIPTS = REPO / "scripts"
TARGET = "x86_64-pc-windows-msvc"


def dependency_notices():
    documents = {}
    listing = []

    def add(name, license_id, files):
        refs = []
        for path in files:
            if not path.is_file():
                continue
            body = path.read_text(encoding="utf-8", errors="replace").strip()
            if body:
                ref = documents.setdefault(body, len(documents) + 1)
                refs.append(str(ref))
        listing.append(f"{name} | {license_id or ''} | {', '.join(refs)}")

    packages = {}
    for project in (REPO, APP / "src-tauri"):
        out = subprocess.check_output([
            "cargo", "metadata", "--offline", "--locked", "--format-version", "1",
            "--filter-platform", TARGET
        ], cwd=project)
        for p in json.loads(out)["packages"]:
            if p["source"]:
                packages[p["name"] + " " + p["version"]] = p
    prefixes = ("LICENSE", "LICENCE", "NOTICE", "COPYING", "UNLICENSE")
    for name, package in sorted(packages.items()):
        base = Path(package["manifest_path"]).parent
        files = [f for f in sorted(base.iterdir()) if f.name.upper().startswith(prefixes)]
        if name.startswith("whisper-rs-sys "):
            files.append(base / "whisper.cpp" / "LICENSE")
        if package["license_file"]:
            f = base / package["license_file"]
            if f not in files:
                files.append(f)
        add("Rust " + name, package["license"], files)
    for name in ("react", "react-dom", "lucide-react", "scheduler", "@tauri-apps/api"):
        path = APP / "node_modules" / name
        p = json.loads((path / "package.json").read_bytes())
        add("JavaScript " + name + " " + p["version"], p["license"], sorted(path.glob("LICENSE*")))
    notice = "Windows dependencies, including build and test dependencies\n"
    notice += "Package | SPDX license | Document numbers\n\n" + "\n".join(listing) + "\n"
    for body, i in documents.items():
        notice += f"\n--- Document {i} ---\n\n{body}\n"
    return notice


def package(root):
    folder = root / "Nosedive-Windows-x64"
    folder.mkdir(parents=True, exist_ok=True)
    paths = [
        REPO / "target/release/nosedive.exe",
        APP / "src-tauri/target/release/nosedive-desktop.exe",
        REPO / "DISCLAIMER.md", REPO / "LICENSE", REPO / "THIRD_PARTY_NOTICES.md",
        REPO / "docs/connections.md", REPO / "docs/windows-control.md",
        REPO / "docs/nose.md", REPO / "apps/vps/nosedive-worker", REPO / "docs/safety.md", REPO / "docs/privacy.md"
    ]
    members = [p.name for p in paths] + ["START.txt", "Dependency-Licenses.txt"]
    archive = folder.with_suffix(".zip")
    checksum = folder.with_suffix(".sha256")
    for item in [folder, archive, checksum] + [folder / name for name in members]:
        if item.is_symlink() or item.resolve().parent not in {root, folder}:
            raise ValueError("Unexpected package path")
    for source in paths:
        if source.suffix == ".md":
            text = source.read_text(encoding="utf-8")
            text = text.replace("../DISCLAIMER.md", "DISCLAIMER.md")
            text = text.replace("(docs/research.md)", "(https://github.com/emircesur/Nosedive/blob/main/docs/research.md)")
            (folder / source.name).write_text(text, encoding="utf-8")
        else:
            shutil.copy2(source, folder / source.name)
    (folder / "START.txt").write_text(
        (SCRIPTS / "windows-start.txt").read_text(encoding="utf-8"), encoding="utf-8-sig")
    (folder / "Dependency-Licenses.txt").write_text(dependency_notices(), encoding="utf-8")
    with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for name in sorted(members):
            z.write(folder / name, folder.name + "/" + name)
    with zipfile.ZipFile(archive) as z:
        if z.testzip() is not None:
            raise ValueError("Archive verification failed")
        for name in members:
            if z.read(folder.name + "/" + name) != (folder / name).read_bytes():
                raise ValueError("Package mismatch for " + name)
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    checksum.write_text(digest + "  " + archive.name + "\n", encoding="ascii")
    print(archive.name, archive.stat().st_size, digest)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, default=REPO / "target/packages")
    package(parser.parse_args().out.resolve())

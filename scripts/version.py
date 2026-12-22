"""Print the release version after checking that every manifest and the changelog agree."""
import argparse
import json
import re
import tomllib
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
DESKTOP = REPO / "apps/desktop"


def versions():
    def toml(path):
        return tomllib.loads(path.read_text(encoding="utf-8"))

    manifest = (REPO / "apps/android/AndroidManifest.xml").read_text(encoding="utf-8")
    return {
        "Cargo.toml": toml(REPO / "Cargo.toml")["workspace"]["package"]["version"],
        "src-tauri/Cargo.toml": toml(DESKTOP / "src-tauri/Cargo.toml")["package"]["version"],
        "tauri.conf.json": json.loads((DESKTOP / "src-tauri/tauri.conf.json").read_bytes())["version"],
        "package.json": json.loads((DESKTOP / "package.json").read_bytes())["version"],
        "AndroidManifest.xml": re.search(r'versionName="([^"]+)"', manifest)[1],
    }


def notes(version):
    text = (REPO / "CHANGELOG.md").read_text(encoding="utf-8")
    section = re.search(rf"^## {re.escape(version)}\b[^\n]*\n(.*?)(?=^## |\Z)", text, re.M | re.S)
    if not section or not section[1].strip():
        raise SystemExit(f"CHANGELOG.md has no notes for {version}")
    return section[1].strip()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--notes", type=Path, help="write the changelog section to this file")
    out = parser.parse_args().notes
    found = versions()
    if len(set(found.values())) != 1:
        raise SystemExit(f"Versions differ: {found}")
    version = found["Cargo.toml"]
    if not re.fullmatch(r"\d+\.\d+\.\d+", version):
        raise SystemExit(f"Unexpected version {version}")
    body = notes(version)
    if out:
        out.write_text(body + "\n", encoding="utf-8")
    print(version)

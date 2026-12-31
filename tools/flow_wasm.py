"""Prepare an independent Horizon WebAssembly project with the same SDK and code.

Run cargo horizon-mod build --wasm inside the new directory. Never install
more than one Flow package in the same instance. Python 3.11 or newer.
"""

import argparse
import re
import tomllib
from pathlib import Path

import flow_visuals


def sources(path, visuals=False):
    paths = [path / "horizon-mod.toml", path / "Cargo.toml"]
    for root in ("src", "assets"):
        paths.extend((path / root).rglob("*"))
    files = {
        p.relative_to(path).as_posix(): p.read_bytes() for p in paths if p.is_file()
    }
    if visuals:
        files = flow_visuals.client_files(files)
    manifest = files["horizon-mod.toml"].decode().replace("\r\n", "\n")
    sdk = tomllib.loads(manifest)["native"]["horizon"]
    if not re.fullmatch("[0-9a-f]{40}", sdk):
        raise ValueError("expected a pinned SDK build")
    before, marker, pins = manifest.partition("\n[native]\n")
    if not marker or "[" in pins:
        raise ValueError("check the native-only declarations")
    files["horizon-mod.toml"] = (
        "\n".join(
            row for row in before.splitlines() if not row.startswith("# A native mod")
        )
        + "\n"
    ).encode()
    files["Cargo.toml"] += f'\n[package.metadata.horizon]\nsdk = "{sdk}"\n'.encode()
    return files


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--visuals", action="store_true")
    args = parser.parse_args()
    files = sources(Path(__file__).resolve().parents[1] / "flow", args.visuals)
    args.out.mkdir()
    for name, data in files.items():
        path = args.out / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)


if __name__ == "__main__":
    main()

"""Verify a complete Flow release against an independently selected Git revision.

Run from the Flow checkout. Supply a clean directory of release assets. This
reads the archives without extracting or executing any downloaded files.
"""

import argparse
import hashlib
import json
import re
import tomllib
from pathlib import Path
from zipfile import ZipFile

import flow_wasm
from flow_bundle import checked_world, git, revision_files, unique, verify
from flow_visuals import client_files

GUIDES = {"FLOW-GUIDE.md", "FLOW-ROADMAP.md", "FLOW-SHOWCASE.md"}
REQUIRED = GUIDES | {
    "Flow.hmod",
    "Flow-Visuals.zip",
    "Flow-source.zip",
    "BUILD.json",
    "CascadeCove.zip",
}
OPTIONAL = {"Flow-dam.mp4", "Flow-Cascade-Cove.mp4", "Flow-Portable.zip"}


def checksums(folder):
    listing = folder / "SHA256SUMS.txt"
    expected = {}
    for line in listing.read_text(encoding="ascii").splitlines():
        match = re.fullmatch(r"([0-9a-f]{64})  ([A-Za-z0-9.-]+)", line)
        if not match or match[2] in expected or match[2] not in REQUIRED | OPTIONAL:
            raise ValueError(f"unexpected checksum line {line!r}")
        expected[match[2]] = match[1]
    if missing := REQUIRED - expected.keys():
        raise ValueError(f"missing releases {sorted(missing)}")
    if {p.name for p in folder.iterdir()} != set(expected) | {listing.name}:
        raise ValueError("asset list differs from checksums")
    for name, digest in expected.items():
        file = folder / name
        if file.is_symlink() or not file.is_file() or file.stat().st_size == 0:
            raise ValueError(f"expected a nonempty file for {name}")
        with file.open("rb") as data:
            if hashlib.file_digest(data, "sha256").hexdigest() != digest:
                raise ValueError(f"checksum mismatch for {name}")
    return expected


def audit(folder, revision):
    expected = checksums(folder)
    commit = (
        git("rev-parse", "--verify", "--end-of-options", revision + "^{commit}")
        .decode()
        .strip()
    )
    game, full = revision_files(commit)
    sources = {}
    with ZipFile(folder / "Flow-source.zip") as archive:
        if archive.namelist() != full:
            raise ValueError("source file list differs from Git")
        for name in full:
            data = git("show", f"{commit}:{name}")
            if (
                archive.getinfo(name).file_size != len(data)
                or archive.read(name) != data
            ):
                raise ValueError(f"source mismatch for {name}")
            if name in game:
                sources[name[5:]] = data
            if name in GUIDES and (folder / name).read_bytes() != data:
                raise ValueError(f"published guide differs from source in {name}")
    layouts = verify(folder / "Flow.hmod", sources)
    verify(folder / "Flow-Visuals.zip", client_files(sources))
    world = checked_world(folder / "CascadeCove.zip", commit)
    mod = tomllib.loads(sources["horizon-mod.toml"].decode())
    receipt = json.loads((folder / "BUILD.json").read_bytes(), object_pairs_hook=unique)
    verified = {
        "source": commit,
        "version": mod["version"],
        "native": mod["native"],
        "layouts": layouts,
        "showcase_sha256": world,
    }
    if "Flow-Portable.zip" in expected:
        verified["wasm"] = flow_wasm.portable(folder, folder / "Flow.hmod", sources)
    if receipt != verified:
        raise ValueError("receipt differs from the tested build or Git")
    return {
        "source": commit,
        "version": mod["version"],
        "sha256": expected,
        "source_files": len(full),
        "gameplay_files": len(sources),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("revision", help="the tag or full commit to compare against")
    parser.add_argument(
        "folder", type=Path, help="all release assets including checksums"
    )
    args = parser.parse_args()
    print(json.dumps(audit(args.folder, args.revision), indent=2))


if __name__ == "__main__":
    main()

"""Compare a built hmod to a Git revision before staging public artifacts."""

import argparse
import hashlib
import json
import re
import shutil
import subprocess
import tomllib
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

from flow_visuals import client_files


def git(*args):
    return subprocess.check_output(["git", *args])


def unique(pairs):
    obj = dict(pairs)
    if len(obj) != len(pairs):
        raise ValueError("Duplicate metadata key")
    return obj


def verify(path, sources):
    with ZipFile(path) as package:
        expected_files = [*sources, "uses.json"]
        if "src/api.rs" in sources:
            expected_files.append("layouts.json")
        if sorted(package.namelist()) != sorted(expected_files):
            raise ValueError(f"Unexpected package entries in {path}")
        for name, expected in sources.items():
            if package.read(name).replace(b"\r\n", b"\n") != expected.replace(
                b"\r\n", b"\n"
            ):
                raise ValueError(f"Package differs from source in {path}: {name}")
        json.loads(package.read("uses.json"), object_pairs_hook=unique)
        if "layouts.json" in expected_files:
            layouts = json.loads(package.read("layouts.json"), object_pairs_hook=unique)
            types = {"Body", "Composition", "Interface", "Optics", "Sample", "Step"}
            if (
                not isinstance(layouts, dict)
                or set(layouts) != {"flow"}
                or not isinstance(layouts["flow"], dict)
                or set(layouts["flow"]) != {f"mod_flow::api::{t}" for t in types}
                or any(
                    not isinstance(h, str) or not re.fullmatch("[0-9a-f]{16}", h)
                    for h in layouts["flow"].values()
                )
            ):
                raise ValueError(f"Unexpected public wire layouts in {path}")
            return layouts


def checked_world(path, commit):
    """Require the byte-identical world exported and exercised by the tests."""
    tested = json.loads(git("show", f"{commit}:flow-proof/cove/world.json"))
    result = hashlib.sha256(path.read_bytes()).hexdigest()
    if tested["sha256"] != result:
        raise ValueError("different showcase build")
    with ZipFile(path) as world:
        if world.testzip() or sorted(world.namelist()) != sorted(tested["entries"]):
            raise ValueError("different or damaged world entries")
    return result


def revision_files(commit):
    files = (
        git(
            "ls-tree",
            "-r",
            "--name-only",
            commit,
            "--",
            "flow/src",
            "flow/assets",
            "flow/Cargo.lock",
            "flow/Cargo.toml",
            "flow/horizon-mod.toml",
        )
        .decode()
        .splitlines()
    )
    docs = [
        "FLOW-GUIDE.md",
        "FLOW-ROADMAP.md",
        "FLOW-SHOWCASE.md",
        "Flow.md",
        "LICENSE",
    ]
    companions = (
        git(
            "ls-tree",
            "-r",
            "--name-only",
            commit,
            "--",
            "tools",
            "flow-proof",
            "flow-examples",
        )
        .decode()
        .splitlines()
    )
    extras = [
        name
        for name in companions
        if not name.startswith("tools/")
        or (
            name.startswith("tools/flow_")
            and name.endswith(".py")
            and name.count("/") == 1
        )
    ]
    return files, sorted(files + docs + extras)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("revision")
    parser.add_argument("package", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--visuals", type=Path, required=True)
    parser.add_argument(
        "--wasm", type=Path, help="also package the tested portable mod"
    )
    parser.add_argument("--clip", type=Path)
    parser.add_argument("--cove-clip", type=Path)
    parser.add_argument("--showcase", type=Path)
    args = parser.parse_args()
    commit = (
        git("rev-parse", "--verify", "--end-of-options", args.revision + "^{commit}")
        .decode()
        .strip()
    )
    files, archive_names = revision_files(commit)
    sources = {p[5:]: git("show", f"{commit}:{p}") for p in files}
    layouts = verify(args.package, sources)
    verify(args.visuals, client_files(sources))
    metadata = tomllib.loads(sources["horizon-mod.toml"].decode())
    if (
        metadata["version"]
        != tomllib.loads(sources["Cargo.toml"].decode())["package"]["version"]
    ):
        raise ValueError("Conflicting mod versions")
    print(commit, metadata["version"], metadata["native"]["horizon"])
    receipt = {
        "source": commit,
        "version": metadata["version"],
        "native": metadata["native"],
    }
    if layouts:
        receipt["layouts"] = layouts
    if args.showcase:
        receipt["showcase_sha256"] = checked_world(args.showcase, commit)
    if args.wasm:
        import flow_wasm

        portable = args.wasm.read_bytes()
        receipt["wasm"] = flow_wasm.receipt(portable, args.package, sources)
    out = args.out
    out.mkdir(parents=True, exist_ok=False)
    shutil.copyfile(args.package, out / "Flow.hmod")
    # The launcher installs the first native .hmod with the requested ID.
    # Both variants use the same asset namespace. Keep one unambiguous
    # gameplay entry and offer the client project as a normal ZIP.
    shutil.copyfile(args.visuals, out / "Flow-Visuals.zip")
    if args.wasm:
        with ZipFile(out / "Flow-Portable.zip", "w") as z:
            z.writestr(ZipInfo("Flow.hmod"), portable)
        if flow_wasm.portable(out, args.package, sources) != receipt["wasm"]:
            raise ValueError("Portable archive did not round trip")
    if args.clip:
        shutil.copyfile(args.clip, out / "Flow-dam.mp4")
    if args.cove_clip:
        shutil.copyfile(args.cove_clip, out / "Flow-Cascade-Cove.mp4")
    if args.showcase:
        shutil.copyfile(args.showcase, out / "CascadeCove.zip")
    (out / "BUILD.json").write_text(
        json.dumps(receipt, indent=2) + "\n", encoding="utf8"
    )

    with ZipFile(out / "Flow-source.zip", "w") as archive:
        for path in archive_names:
            archive.writestr(
                ZipInfo(path), git("show", f"{commit}:{path}"), ZIP_DEFLATED
            )
    with ZipFile(out / "Flow-source.zip") as archive:
        if archive.testzip() or archive.namelist() != archive_names:
            raise ValueError("source archive did not round trip")
    for path in ["FLOW-GUIDE.md", "FLOW-ROADMAP.md", "FLOW-SHOWCASE.md"]:
        (out / Path(path).name).write_bytes(git("show", f"{commit}:{path}"))
    for name in (
        "Flow.hmod",
        "Flow-Visuals.zip",
        "Flow-source.zip",
        "CascadeCove.zip",
    ):
        path = out / name
        if path.exists() and path.stat().st_size == 0:
            raise ValueError(f"empty distribution {name}")
    with (out / "SHA256SUMS.txt").open("w", encoding="ascii", newline="\n") as sums:
        for path in sorted(out.iterdir()):
            if path.name != "SHA256SUMS.txt":
                print(
                    hashlib.sha256(path.read_bytes()).hexdigest(),
                    " " + path.name,
                    file=sums,
                )


if __name__ == "__main__":
    main()

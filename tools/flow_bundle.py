"""Compare a built hmod to a Git revision before staging public artifacts."""

import argparse
import hashlib
import json
import shutil
import subprocess
import tomllib
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

from flow_visuals import client_files


def git(*args):
    return subprocess.check_output(["git", *args])


def verify(path, sources):
    with ZipFile(path) as package:
        if sorted(package.namelist()) != sorted([*sources, "uses.json"]):
            raise ValueError(f"Unexpected package entries in {path}")
        for name, expected in sources.items():
            if package.read(name).replace(b"\r\n", b"\n") != expected.replace(
                b"\r\n", b"\n"
            ):
                raise ValueError(f"Package differs from source in {path}: {name}")
        json.loads(package.read("uses.json"))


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


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("revision")
    parser.add_argument("package", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--visuals", type=Path, required=True)
    parser.add_argument("--clip", type=Path)
    parser.add_argument("--cove-clip", type=Path)
    parser.add_argument("--showcase", type=Path)
    args = parser.parse_args()
    commit = git("rev-parse", "--verify", args.revision + "^{commit}").decode().strip()
    files = (
        git(
            "ls-tree",
            "-r",
            "--name-only",
            commit,
            "--",
            "flow/src",
            "flow/assets",
            "flow/Cargo.toml",
            "flow/horizon-mod.toml",
        )
        .decode()
        .splitlines()
    )
    sources = {p[5:]: git("show", f"{commit}:{p}") for p in files}
    verify(args.package, sources)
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
    if args.showcase:
        receipt["showcase_sha256"] = checked_world(args.showcase, commit)
    out = args.out
    out.mkdir(parents=True, exist_ok=False)
    shutil.copyfile(args.package, out / "Flow.hmod")
    shutil.copyfile(args.visuals, out / "Flow-Visuals.hmod")
    if args.clip:
        shutil.copyfile(args.clip, out / "Flow-dam.mp4")
    if args.cove_clip:
        shutil.copyfile(args.cove_clip, out / "Flow-Cascade-Cove.mp4")
    if args.showcase:
        shutil.copyfile(args.showcase, out / "CascadeCove.zip")
    (out / "BUILD.json").write_text(
        json.dumps(receipt, indent=2) + "\n", encoding="utf8"
    )
    docs = ["FLOW-GUIDE.md", "FLOW-ROADMAP.md", "FLOW-SHOWCASE.md", "Flow.md", "LICENSE"]
    tools = [
        name
        for name in git("ls-tree", "-r", "--name-only", commit, "--", "tools")
        .decode()
        .splitlines()
        if name.startswith("tools/flow_")
        and name.endswith(".py")
        and name.count("/") == 1
    ]
    proof = (
        git("ls-tree", "-r", "--name-only", commit, "--", "flow-proof", "flow-examples")
        .decode()
        .splitlines()
    )
    with ZipFile(out / "Flow-source.zip", "w") as archive:
        for path in sorted(files + docs + tools + proof):
            archive.writestr(
                ZipInfo(path), git("show", f"{commit}:{path}"), ZIP_DEFLATED
            )
    with ZipFile(out / "Flow-source.zip") as archive:
        if archive.testzip() or archive.namelist() != sorted(
            files + docs + tools + proof
        ):
            raise ValueError("source archive did not round trip")
    for path in ["FLOW-GUIDE.md", "FLOW-ROADMAP.md", "FLOW-SHOWCASE.md"]:
        (out / Path(path).name).write_bytes(git("show", f"{commit}:{path}"))
    for name in (
        "Flow.hmod",
        "Flow-Visuals.hmod",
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

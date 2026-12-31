"""Compare a built hmod to a Git revision before staging public artifacts."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tomllib
from zipfile import ZipFile, ZIP_DEFLATED, ZipInfo


def git(*args):
    return subprocess.check_output(["git", *args])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("revision")
    parser.add_argument("package", type=Path)
    parser.add_argument("out", type=Path)
    args = parser.parse_args()
    commit = git("rev-parse", "--verify", args.revision + "^{commit}").decode().strip()
    files = git("ls-tree", "-r", "--name-only", commit, "--", "flow/src", "flow/assets",
                "flow/Cargo.toml", "flow/horizon-mod.toml").decode().splitlines()
    sources = {p[5:]: git("show", f"{commit}:{p}") for p in files}
    with ZipFile(args.package) as package:
        if sorted(package.namelist()) != sorted([*sources, "uses.json"]):
            raise ValueError("Unexpected package entries")
        for name, expected in sources.items():
            if package.read(name).replace(b"\r\n", b"\n") != expected.replace(b"\r\n", b"\n"):
                raise ValueError(f"Package differs from {commit}: {name}")
        json.loads(package.read("uses.json"))
    metadata = tomllib.loads(sources["horizon-mod.toml"].decode())
    if metadata["version"] != tomllib.loads(sources["Cargo.toml"].decode())["package"]["version"]:
        raise ValueError("Conflicting mod versions")
    print(commit, metadata["version"], metadata["native"]["horizon"])
    out = args.out
    out.mkdir(parents=True, exist_ok=False)
    shutil.copyfile(args.package, out / "Flow.hmod")
    docs = ["FLOW-GUIDE.md", "FLOW-ROADMAP.md", "Flow.md", "LICENSE", "tools/flow_basin.py",
            "tools/flow_bundle.py", "tools/flow_capture.py", "tools/flow_auto.py",
            "tools/flow_living.py", "tools/flow_dam.py", "tools/flow_perf.py", "tools/flow_report.py"]
    proof = git("ls-tree", "-r", "--name-only", commit, "--", "flow-proof").decode().splitlines()
    with ZipFile(out / "Flow-source.zip", "w") as archive:
        for path in sorted(files + docs + proof):
            archive.writestr(ZipInfo(path), git("show", f"{commit}:{path}"), ZIP_DEFLATED)
    for path in ["FLOW-GUIDE.md", "flow-proof/dam/flood-8.png", "flow-proof/dam/dam.json"]:
        (out / Path(path).name).write_bytes(git("show", f"{commit}:{path}"))
    with (out / "SHA256SUMS.txt").open("w", encoding="ascii", newline="\n") as sums:
        for path in sorted(out.iterdir()):
            if path.name != "SHA256SUMS.txt":
                print(hashlib.sha256(path.read_bytes()).hexdigest(), " " + path.name, file=sums)


if __name__ == "__main__":
    main()

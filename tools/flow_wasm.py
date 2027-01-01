"""Prepare an independent Horizon WebAssembly project with the same SDK and code.

Run cargo horizon-mod build --wasm inside the new directory. Never install
more than one Flow package in the same instance. Python 3.11 or newer.
"""

import argparse
import hashlib
import json
import re
import tomllib
from io import BytesIO
from pathlib import Path
from zipfile import ZipFile

import flow_bundle
import flow_visuals


def sources(path, visuals=False):
    paths = [path / "horizon-mod.toml", path / "Cargo.toml", path / "Cargo.lock"]
    for root in ("src", "assets"):
        paths.extend((path / root).rglob("*"))
    files = {
        p.relative_to(path).as_posix(): p.read_bytes() for p in paths if p.is_file()
    }
    return project(files, visuals)


def project(files, visuals=False):
    files = flow_visuals.client_files(files) if visuals else files.copy()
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


def verify(package, native, files):
    """Check the SDK's compiled package against the native public interface."""
    layouts = flow_bundle.verify(native, files)
    expected = project(files)
    with ZipFile(package) as z:
        names = [*expected, "mod.wasm", "layouts.json", "uses.json"]
        if sorted(z.namelist()) != sorted(names):
            raise ValueError("Unexpected WebAssembly package entries")
        if sum(entry.file_size for entry in z.infolist()) > 64 * 1024 * 1024:
            raise ValueError("WebAssembly package exceeds the release review limit")
        manifest = tomllib.loads(z.read("horizon-mod.toml").decode())
        wasm = manifest.pop("wasm")
        if manifest != tomllib.loads(expected.pop("horizon-mod.toml").decode()):
            raise ValueError("Unexpected WebAssembly manifest")
        if set(wasm) != {"sha512", "toolchain"} or not re.fullmatch(
            r"\d+\.\d+\.\d+ [a-f0-9]{40}", wasm["toolchain"]
        ):
            raise ValueError("Unexpected WebAssembly toolchain metadata")
        module = z.read("mod.wasm")
        if not module.startswith(b"\x00asm\x01\x00\x00\x00") or (
            hashlib.sha512(module).hexdigest() != wasm["sha512"]
        ):
            raise ValueError("Invalid WebAssembly module or digest")
        for name, data in expected.items():
            if z.read(name).replace(b"\r\n", b"\n") != data.replace(b"\r\n", b"\n"):
                raise ValueError(f"WebAssembly source mismatch in {name}")
        json.loads(z.read("uses.json"), object_pairs_hook=flow_bundle.unique)
        if (
            json.loads(z.read("layouts.json"), object_pairs_hook=flow_bundle.unique)
            != layouts
        ):
            raise ValueError("The native and WebAssembly interfaces differ")
    return wasm


def receipt(data, native, files):
    """Bind the exact directly loadable mod to the same source and native API."""
    module = verify(BytesIO(data), native, files)
    return {"sha256": hashlib.sha256(data).hexdigest(), **module}


def portable(folder, native, files):
    with ZipFile(folder / "Flow-Portable.zip") as z:
        if (
            z.namelist() != ["Flow.hmod"]
            or z.getinfo("Flow.hmod").file_size > 64 * 1024**2
        ):
            raise ValueError("Expected one portable Flow.hmod")
        return receipt(z.read("Flow.hmod"), native, files)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "out", type=Path, help="New project, or built package with --check"
    )
    parser.add_argument("--visuals", action="store_true")
    parser.add_argument(
        "--check",
        nargs=2,
        metavar=("NATIVE", "REVISION"),
        help="Compare a gameplay build with a native archive and Git revision",
    )
    args = parser.parse_args()
    if args.check:
        if args.visuals:
            parser.error("--check compares gameplay packages only")
        native, revision = args.check
        commit = (
            flow_bundle.git(
                "rev-parse", "--verify", "--end-of-options", f"{revision}^{{commit}}"
            )
            .decode()
            .strip()
        )
        paths, _ = flow_bundle.revision_files(commit)
        files = {p[5:]: flow_bundle.git("show", f"{commit}:{p}") for p in paths}
        print(json.dumps(verify(args.out, Path(native), files), indent=2))
        return
    files = sources(Path(__file__).resolve().parents[1] / "flow", args.visuals)
    args.out.mkdir()
    for name, data in files.items():
        path = args.out / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)


if __name__ == "__main__":
    main()

"""Compose Flow's pipelines with the stock SDK revision for local Naga checks.

Run from a Git clone with the pinned Horizon revision available. Output is
disposable. The final acceptance check is Horizon's own pipeline loader.
"""

import argparse
import re
import subprocess
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PIN = tomllib.loads((ROOT / "flow/horizon-mod.toml").read_text(encoding="utf-8"))[
    "native"
]["horizon"]


def source(path):
    return subprocess.check_output(
        ["git", "show", f"{PIN}:crates/{path}"], cwd=ROOT
    ).decode()


def compose(out):
    code = source("horizon-client-render/src/mod_pipelines.rs")
    stages = source("horizon-shader-api/src/stages.rs")

    def section(name):
        hit = re.search(
            r"const " + name + r': &str = "((?:[^"\\]|\\.)*)";',
            code + "\n" + stages,
            re.DOTALL,
        )
        if not hit:
            raise ValueError("inspect the current Horizon shader composer for " + name)
        return hit[1].replace("\\\n", "").replace(r"\"", '"').replace("\\n", "\n")

    binding = int(re.search(r"const FIRST_BUFFER_BINDING: u32 = (\d+);", code)[1])
    base = ROOT / "flow/assets/flow/shaders/pipeline"
    gauge = (
        ROOT / "flow-examples/tideglass/assets/tideglass/shaders/pipeline/gauge.wgsl"
    )
    out.mkdir(parents=True, exist_ok=True)
    for path in [*sorted(base.glob("*.wgsl")), gauge]:
        name = path.stem
        depth = name not in {"surface", "inland", "drift", "lens"}
        header = section("PRELUDE_TYPES")
        if depth:
            header += section("SURFACE_PRELUDE")
        if depth or name == "inland":
            header += section("SCENE_DEPTH_PRELUDE")
        if name == "lagoon":
            header += f"@group(2) @binding({binding}) var<storage, read> cove: array<vec4<f32>>;\n"
        if name == "inland":
            header += f"@group(2) @binding({binding}) var<storage, read> banks: array<vec4<f32>>;\n"
        header += section("COLOR_HELPERS")
        body = path.read_text(encoding="utf-8")
        tail = (
            section("ENTRIES")
            + section("FRAGMENT_HELPERS")
            + section("DEPTH_ENTRIES" if depth else "COLOR_ENTRIES")
        )
        dest = out / path.name
        with dest.open("x", encoding="utf-8", newline="\n") as file:
            file.write(header + body + "\n" + tail)
        print(path.name, len(header.splitlines()), "header lines", PIN)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    compose(parser.parse_args().out)

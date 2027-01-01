"""Survey the finished Anvil files or package a clean generated Cascade Cove.

Use --survey to check a fresh world without modifying it. The --package
path only accepts a NEW zip path and always starts from the generator. It
cannot package the contents of a personal save.
"""

import argparse
import io
import json
import math
import re
import struct
import tempfile
import zipfile
import zlib
from functools import lru_cache
from pathlib import Path

import flow_cove
import nbtlib as n
from flow_basin import require
from flow_cove_sites import SITE_VIEWS

REGIONS = "dimensions/minecraft/overworld/region"
FILES = {"level.dat", "horizon-mod-data/flow/showcase.bin"}
FILES.update(
    "data/minecraft/" + name + ".dat"
    for name in ("weather", "game_rules", "world_clocks", "world_gen_settings")
)
FILES.update(f"{REGIONS}/r.{x}.{z}.mca" for x in (-1, 0) for z in (-1, 0))
CLEAR = {"air", "seagrass", "water", "kelp", "kelp_plant", "cave_air"}


def packed(data, bits, i):
    per = 64 // bits
    return (int(data[i // per]) >> (i % per * bits)) & ((1 << bits) - 1)


class World:
    def __init__(self, path):
        require(
            {p.relative_to(path).as_posix() for p in path.rglob("*") if p.is_file()}
            == FILES,
            "expected only the generator's 10 public files",
        )
        require(
            (path / "horizon-mod-data/flow/showcase.bin").read_bytes() == b"FCOVE\x01",
            "missing activation record",
        )
        self.chunks = {}
        self.chunk = lru_cache(maxsize=16)(self._read_chunk)
        for file in sorted((path / REGIONS).glob("*.mca")):
            data = file.read_bytes()
            _, x, z, _ = file.name.split(".")
            for i in range(1024):
                (ref,) = struct.unpack_from(">I", data, i * 4)
                if not ref:
                    continue
                offset = (ref >> 8) * 4096
                length, codec = struct.unpack_from(">IB", data, offset)
                require(
                    codec == 2
                    and offset >= 8192
                    and 1 < length <= (ref % 256) * 4096 - 4,
                    "bad chunk header",
                )
                pos = (int(x) * 32 + i % 32, int(z) * 32 + i // 32)
                self.chunks[pos] = data[offset + 5 : offset + 4 + length]
        # Accept exactly the legacy core or its five-chunk survey extension.
        # A missing edge or a mixed set of region files is still an error.
        require(
            any(
                set(self.chunks) == {
                    (x, z)
                    for x in range(-10 - pad, 10 + pad)
                    for z in range(-14 - pad, 8 + pad)
                }
                for pad in (0, 5)
            ),
            "incomplete region set",
        )

    def _read_chunk(self, cx, cz):
        tag = n.File.parse(io.BytesIO(zlib.decompress(self.chunks[cx, cz])))
        require((tag["xPos"], tag["zPos"]) == (cx, cz), "incorrect position")
        return tag

    def block(self, x, y, z):
        x, y, z = map(math.floor, (x, y, z))
        section = self.chunk(x // 16, z // 16)["sections"][y // 16 + 4]
        require(section["Y"] == y // 16, "bad section position")
        states = section["block_states"]
        palette = states["palette"]
        index = (y % 16 * 16 + z % 16) * 16 + x % 16
        i = (
            0
            if len(palette) == 1
            else packed(states["data"], max(4, (len(palette) - 1).bit_length()), index)
        )
        name = palette[i]
        if isinstance(name, n.Compound):
            name = name.get("id", name.get(""))
        return str(name).removeprefix("minecraft:")

    def top(self, x, z):
        h = self.chunk(x // 16, z // 16)["Heightmaps"]["MOTION_BLOCKING_NO_LEAVES"]
        return packed(h, 9, z % 16 * 16 + x % 16) - 64


def route():
    # Read the actual key positions and evaluate the same Catmull-Rom spline
    # in the saved world, independent of the in-game rendering code.
    source = (Path(__file__).resolve().parents[1] / "flow/src/showcase.rs").read_text(
        "utf8"
    )
    body = source.split("const COURSE:", 1)[1].split("const TICKS:", 1)[0]
    keys = [
        tuple(map(float, v.split(",")))
        for v in re.findall(r"\(\s*\[([-.,\d ]+)\]\s*,\s*\[", body)
    ]
    dt = int(re.search(r"const TICKS: usize = (\d+);", source)[1])
    require(len(keys) > 2, "missing camera keys")
    for i in range(len(keys) - 1):
        path = [
            keys[max(0, i - 1)],
            keys[i],
            keys[i + 1],
            keys[min(len(keys) - 1, i + 2)],
        ]
        for j in range(dt):
            t = j / dt
            yield (
                i * dt + j,
                tuple(
                    b
                    + 0.5
                    * t
                    * (
                        (c - a)
                        + t * ((2 * a - 5 * b + 4 * c - d) + t * (3 * (b - c) + d - a))
                    )
                    for a, b, c, d in zip(*path, strict=True)
                ),
            )


def inspect(world):
    require(world.block(-9, 68, 8) == "spruce_planks", "missing overlook")
    require(
        world.block(-9, 69, 8) == "air" and world.block(-9, 70, 8) == "air",
        "spawn obstructed",
    )
    water_lip = world.block(0, 174, -13)
    require(water_lip == "water", "river does not reach the lip")
    # Sample every fourth column, rejecting tree tips as mountain evidence.
    peak = (-64, 0, 0)
    for cx, cz in sorted(world.chunks):
        for x in range(cx * 16, cx * 16 + 16, 4):
            for z in range(cz * 16, cz * 16 + 16, 4):
                top = world.top(x, z)
                if top > peak[0] and world.block(x, top - 1, z) in {
                    "stone",
                    "moss_block",
                    "grass_block",
                    "gravel",
                    "andesite",
                    "tuff",
                    "snow_block",
                }:
                    peak = (top, x, z)
    visits = {}
    for name, (p, _) in SITE_VIEWS.items():
        x, y, z = p
        visits[name] = world.block(x, y + 1.62, z)
    clipped = []
    submerged = 0
    for tick, (x, y, z) in route():
        name = world.block(x, y + 1.62, z)
        if name == "water":
            submerged += 1
        clearance = {name}
        for dx in (-0.18, 0.18):
            for dz in (-0.18, 0.18):
                for dy in (1.4, 1.7):
                    clearance.add(world.block(x + dx, y + dy, z + dz))
        if clearance - CLEAR:
            clipped.append(
                (
                    tick,
                    tuple(map(math.floor, (x, y + 1.62, z))),
                    sorted(clearance - CLEAR),
                )
            )
    return {
        "chunks": len(world.chunks),
        "mountain_sample": [peak[1], peak[0], peak[2]],
        "relief": peak[0] - flow_cove.SEA,
        "views": visits,
        "camera_ticks": tick + 1,
        "underwater": submerged,
        "drop_blocks": flow_cove.LIP[1] - flow_cove.SEA,
        "blocked_frames": len(clipped),
        "obstructions": clipped[::8],
    }


def validate(result):
    require(
        150 <= result["relief"] <= 250, "mountains outside the specified height band"
    )
    require(result["blocked_frames"] == 0, "camera hits terrain")
    require(set(result["views"].values()) <= CLEAR, "obstructed visitor camera")
    require(result["underwater"] > 10, "missing underwater pass")


def package(destination, relief=None, climate=None):
    with tempfile.TemporaryDirectory(prefix="flow-cove-") as tmp:
        root = Path(tmp) / "CascadeCove"
        flow_cove.create(root, relief, climate)
        result = inspect(World(root))
        print(json.dumps(result, indent=2))
        validate(result)
        with zipfile.ZipFile(destination, "x") as archive:
            for rel in sorted(FILES):
                entry = zipfile.ZipInfo("CascadeCove/" + rel, (2026, 12, 31, 0, 0, 0))
                entry.compress_type = zipfile.ZIP_DEFLATED
                archive.writestr(entry, (root / rel).read_bytes())
        with zipfile.ZipFile(destination) as archive:
            require(archive.testzip() is None, "corrupt archive")
            require(
                set(archive.namelist()) == {"CascadeCove/" + rel for rel in FILES},
                "zip contents differ",
            )
            for rel in FILES:
                require(
                    archive.read("CascadeCove/" + rel) == (root / rel).read_bytes(),
                    "zip content differs",
                )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--survey", type=Path)
    mode.add_argument("--package", type=Path)
    parser.add_argument("--relief", type=Path, help="use an audited stock terrain survey when packaging")
    parser.add_argument("--climate", type=Path, help="use a matching stock sea-level climate grid")
    args = parser.parse_args()
    if args.climate and not args.relief:
        parser.error("--climate needs --relief")
    if args.relief and not args.package:
        parser.error("--relief needs --package")
    if args.survey:
        result = inspect(World(args.survey))
        print(json.dumps(result, indent=2))
        validate(result)
    else:
        package(args.package, args.relief, args.climate)


if __name__ == "__main__":
    main()

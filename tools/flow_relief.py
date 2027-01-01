"""Measure the natural seabed and ground around Cascade Cove in stock Horizon.

Only the elevation and sea-level biome grids and their records belong in the source
tree. All game state, generated chunks and player files stay in a fresh lab.
Requires Python 3.11+, NumPy and nbtlib, like the Cove generator.
"""

import argparse
import gzip
import hashlib
import io
import json
import zlib
from pathlib import Path
from types import SimpleNamespace

import nbtlib
import numpy as np

from flow_basin import require
from flow_client_only import STOCK
from flow_loopback import PLAYERS, instance

SEED = 743712
BUILD = "0632bb989214233e82dcd837950a521c15d97d02"
# Half-open chunk bounds. Reserve a full extra chunk around the proposed
# coastline so edge checks compare to the original neighbouring terrain.
WEST, NORTH, EAST, SOUTH = -16, -20, 16, 14
SHAPE = (16 * (SOUTH - NORTH), 16 * (EAST - WEST))
GROUND = frozenset("""
bedrock stone granite andesite diorite tuff gravel sand red_sand sandstone
red_sandstone smooth_sandstone dirt grass_block coarse_dirt rooted_dirt
podzol mycelium moss_block pale_moss_block mud clay muddy_mangrove_roots
terracotta deepslate snow_block packed_ice calcite dripstone_block
""".split())


def unpack(data, count, bits):
    """Anvil packed arrays never straddle a 64-bit boundary."""
    words = np.asarray(data, dtype=np.int64).view(np.uint64)
    offsets = np.arange(0, (64 // bits) * bits, bits, dtype=np.uint64)
    require(len(words) == (count + len(offsets) - 1) // len(offsets), "bad word count")
    return ((words[:, None] >> offsets) & ((1 << bits) - 1)).ravel()[:count]


def name(entry):
    if isinstance(entry, str):
        return str(entry).removeprefix("minecraft:")
    return str(entry.get("id", entry.get("", ""))).removeprefix("minecraft:")


def ground(chunk):
    """First open Y over natural supporting ground, in [z, x] order.

    A world surface map includes logs, canopies, ice and ocean water. Scan
    the actual palette instead. Check against the independently saved ceiling.
    """
    levels = np.full((16, 16), -64, dtype=np.int16)
    for sec in sorted(chunk["sections"], key=lambda v: -int(v["Y"])):
        if levels.min() > -64:
            break
        state = sec.get("block_states")
        if not state:
            continue
        palette = [name(v) for v in state["palette"]]
        solid = np.array([
            b in GROUND or b.endswith(("_ore", "_terracotta")) for b in palette
        ], dtype=bool)
        if not solid.any():
            continue
        y = int(sec["Y"]) * 16
        if len(palette) == 1:
            np.maximum(levels, y + 16, out=levels)
            continue
        bits = max(4, (len(palette) - 1).bit_length())
        blocks = solid[unpack(state["data"], 4096, bits)].reshape(16, 16, 16)
        highest = y + 16 - np.argmax(blocks[::-1], axis=0)
        np.maximum(levels, np.where(blocks.any(axis=0), highest, -64), out=levels)
    require(levels.min() > -64, "column without ground")
    maps = chunk["Heightmaps"]
    upper = unpack(maps["WORLD_SURFACE"], 256, 9).reshape(16, 16).astype(int) - 64
    require((levels <= upper).all(), "support above world surface")
    return levels


def read_chunk(data, x, z):
    offset = 4 * ((x % 32) + 32 * (z % 32))
    start = int.from_bytes(data[offset:offset + 3], "big") * 4096
    if start == 0:
        return None
    n = int.from_bytes(data[start:start + 4], "big")
    require(data[start + 4] == 2 and n > 1 and start + n + 4 <= len(data), "chunk header")
    payload = zlib.decompress(data[start + 5:start + n + 4])
    chunk = nbtlib.File.parse(io.BytesIO(payload))
    require((int(chunk["xPos"]), int(chunk["zPos"])) == (x, z), "wrong chunk")
    if str(chunk["status"]) != "minecraft:full":
        return None
    return chunk


def sample(directory, extract=ground, dtype=np.int16):
    cells = np.empty(SHAPE, dtype=dtype)
    missing = []
    for rx in range(WEST // 32, (EAST - 1) // 32 + 1):
        for rz in range(NORTH // 32, (SOUTH - 1) // 32 + 1):
            data = (directory / f"r.{rx}.{rz}.mca").read_bytes()
            for z in range(max(NORTH, rz * 32), min(SOUTH, rz * 32 + 32)):
                for x in range(max(WEST, rx * 32), min(EAST, rx * 32 + 32)):
                    chunk = read_chunk(data, x, z)
                    if chunk is None:
                        missing.append([x, z])
                        continue
                    a, b = (z - NORTH) * 16, (x - WEST) * 16
                    cells[a:a + 16, b:b + 16] = extract(chunk)
    require(not missing, f"{len(missing)} missing chunks including {missing[:10]}")
    return cells


def sea_biomes(chunk):
    """One 16 by 16 plane at sea level. 26.4 stores 4096 block biomes in YZX order."""
    section = next(s for s in chunk["sections"] if int(s["Y"]) == 3)
    field = section["biomes"]
    names = np.asarray([str(s) for s in field["palette"]], dtype=object)
    require(0 < len(names) <= 256, "invalid biome palette")
    if len(names) == 1:
        return np.full((16, 16), names[0], dtype=object)
    bits = (len(names) - 1).bit_length()
    # The top layer of section 3 is Y 63.
    indices = unpack(field["data"], 4096, bits)
    require(indices.max() < len(names), "invalid biome index")
    return names[indices[-256:]].reshape(16, 16)


def save_biomes(folder, directory):
    """Keep one indexed climate plane paired with the public height survey."""
    survey = json.loads((folder / "relief.json").read_bytes())
    require(survey["stock"] == STOCK[BUILD] and survey["seed"] == SEED, "wrong stock survey")
    grid = sample(directory, sea_biomes, object)
    names, indices = np.unique(grid.ravel(), return_inverse=True)
    require(len(names) <= 256 and all(n.startswith("minecraft:") for n in names),
            "unknown surveyed biomes")
    raw = indices.astype(np.uint8).tobytes()
    climate = dict(
        source=survey["sha256"], y=63, shape=SHAPE, palette=names.tolist(),
        format="One palette index per column, unsigned byte, rows Z then columns X",
        sha256=hashlib.sha256(raw).hexdigest(),
    )
    (folder / "climate.u8.gz").write_bytes(gzip.compress(raw, mtime=0))
    (folder / "climate.json").write_text(json.dumps(climate, indent=2) + "\n", encoding="utf8")
    print(dict(zip(names, np.bincount(indices).tolist())))


def evidence(folder, data):
    raw = data.astype("<i2").tobytes()
    packed = gzip.compress(raw, compresslevel=9, mtime=0)
    require(gzip.decompress(packed) == raw, "bad archive")
    (folder / "relief.i16.gz").write_bytes(packed)
    record = dict(
        stock=STOCK[BUILD], revision=BUILD, seed=SEED,
        region=[WEST, NORTH, EAST, SOUTH], shape=SHAPE,
        format="signed little-endian 16-bit Y over ground, rows Z then columns X",
        bounds=[int(data.min()), int(data.max())],
        columns=int(data.size), chunks=int(data.size // 256),
        sea_or_lower=int((data <= 63).sum()), sha256=hashlib.sha256(raw).hexdigest(),
    )
    (folder / "relief.json").write_text(json.dumps(record, indent=2) + "\n", encoding="utf8")
    print(record)


def survey(args):
    require(not (args.stock.parent / "native-mods.json").exists(), "stock required")
    with args.stock.open("rb") as f:
        require(hashlib.file_digest(f, "sha256").hexdigest() == STOCK[BUILD], "stock revision")
    args.output.mkdir(parents=True)
    config = SimpleNamespace(
        client=args.stock, ctl=args.ctl, resources=args.resources, output=args.output,
        render_distance=9, lan=True, capture_size=(640, 360),
    )
    with instance(config, "survey", PLAYERS[0], world="Natural", seed=SEED) as c:
        c.command("gamemode spectator @s")
        c.command("weather clear 12000")
        c.command("time set noon")
        c.call("key", "f1", "tap")
        xs = (-12, -4, 4, 12)
        for row, z in enumerate((-16, -7, 1, 9)):
            for x in (xs if row % 2 == 0 else reversed(xs)):
                c.command(f"tp @s {x * 16 + 8} 187 {z * 16 + 8} 0 58")
                c.call("wait", 12)
                c.call("wait-for", "loaded", "--timeout", 55)
                c.call("wait", 69)
                c.call("screenshot", args.output / f"stock-{x}-{z}.png")
                print("surveyed", x, z, flush=True)
    world = args.output / PLAYERS[0] / "saves/Natural"
    region = world / "dimensions/minecraft/overworld/region"
    evidence(args.output, sample(region))
    save_biomes(args.output, region)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for field in ("stock", "ctl", "resources", "output"):
        parser.add_argument("--" + field, type=Path, required=True)
    survey(parser.parse_args())

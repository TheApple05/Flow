"""Build Flow's standalone vanilla-block field site in a NEW world folder.

Uses nbtlib 2.0.4 and NumPy. Writes original terrain only, without copying
game resources or an existing player's save. Horizon creates world metadata.
"""

import argparse
import io
import math
import struct
import zlib
from pathlib import Path

import nbtlib as n
import numpy as np

SEED = 743712
SEA = 63
ORIGIN = (-16, SEA, -12)
LIP = (0, 175, -10)
NAMES = [
    "air",
    "stone",
    "bedrock",
    "deepslate",
    "andesite",
    "tuff",
    "moss_block",
    "dirt",
    "grass_block",
    "gravel",
    "sand",
    "water",
    "spruce_log",
    "spruce_leaves",
    "oak_log",
    "oak_leaves",
    "mossy_cobblestone",
    "cobblestone",
    "fern",
    "short_grass",
    "poppy",
    "dandelion",
    "azure_bluet",
    "light_gray_wool",
    "smooth_basalt",
    "calcite",
    "dark_oak_log",
    "dark_oak_leaves",
    "seagrass",
    "clay",
    "podzol",
    "coarse_dirt",
    "sea_lantern",
    "snow_block",
    "packed_ice",
    "oak_planks",
    "stone_bricks",
    "glass",
    "lantern",
    "oak_fence",
    "oxidized_copper",
    "polished_deepslate",
    "polished_andesite",
    "stripped_spruce_log",
    "spruce_planks",
    "birch_planks",
    "bricks",
    "red_wool",
    "gold_block",
]
BLOCK = {name: i for i, name in enumerate(NAMES)}
AIR, STONE, WATER = (BLOCK[x] for x in ("air", "stone", "water"))
LEAF = [BLOCK[k] for k in NAMES if k.endswith("_leaves")]


def noise(x, z, wavelength, seed):
    """Grid noise with cubic fade. Chunk and world borders share the same field."""
    u, v = x / wavelength, z / wavelength
    i, j = np.floor(u).astype(np.int64), np.floor(v).astype(np.int64)

    def sample(dx, dz):
        v = (i + dx) * 1597334677 + (j + dz) * 3812015801 + seed
        v = ((v ^ (v >> 15)) * 2246822519) & 0xFFFFFFFF
        return ((v ^ (v >> 13)) / 2147483648.0) - 1

    u, v = u - i, v - j
    u, v = u * u * (3 - 2 * u), v * v * (3 - 2 * v)
    return (sample(0, 0) * (1 - u) + sample(1, 0) * u) * (1 - v) + (
        sample(0, 1) * (1 - u) + sample(1, 1) * u
    ) * v


def landscape():
    # z, y, x. A single sea-level datum connects all eight sites.
    left, back, width, length = -160, -224, 320, 352
    z, x = np.mgrid[back : back + length, left : left + width]
    rng = np.random.default_rng(SEED)

    def bump(cx, cz, w, d):
        return np.exp(-(((x - cx) / w) ** 2 + ((z - cz) / d) ** 2))

    def rough(scale, k=0):
        return noise(x, z, scale, SEED + 192373 * k)

    def smooth(t):
        t = np.clip(t, 0, 1)
        return t * t * (3 - 2 * t)

    ridge = rough(52) * 16 + rough(18, 2) * 7 + rough(6, 4) * 3
    detail = rough(3, 9) + 0.47 * rough(1, 10)
    shore = 43 + 15 * rough(41, 7) + 3 * rough(10, 9)
    shore += 16 * bump(0, 62, 40, 40)
    # A receding wall on the left and a stepped, projecting headland on the right.
    lip = -13 + 6 * rough(13, 12) + 2 * detail + 0.26 * np.abs(x)
    lip = np.where(np.abs(x) < 6, -13, lip)
    apron = (np.abs(x) - shore + z * 0.25) + 7 * rough(16, 3)
    mountain = 170 + 36 * smooth((-z - 12) / 115) + ridge + detail
    mountain += 69 * bump(-51, -77, 21, 32) + 49 * bump(60, -42, 23, 34)
    mountain += 52 * bump(31, -180, 24, 24)
    # Cut a gorge through a sequence of offset, wooded terraces. Keep the
    # unsupported length of the central lip short enough for the plunge pool.
    flank = smooth((np.abs(x) - 4) / 15)
    shelves = 1 + flank * (23 + 9 * rough(23, 24) + 3 * rough(7, 19))
    south = smooth((z - lip + shelves * 0.52) / (shelves + 1.5))
    south = 0.44 * south + 0.56 * (np.floor(south * 6) / 6)
    mountain *= 1 - 0.58 * smooth((np.abs(x) - 63) / 74.0)
    h = 55 + rough(19, 8) * 3 + detail + 4 * bump(0, 3, 20, 16)
    h -= 25 * smooth((z - 36) / 70.0) + 14 * bump(9, 88, 26, 19)
    h += np.clip(apron + 6, 0, 56) * 0.76 + 15 * bump(73, 14, 27, 33)
    h = h * south + np.maximum(h, mountain) * (1 - south)
    h += south * (32 * bump(-29, -6, 13, 13) + 22 * bump(24, -10, 11, 21))
    # Breakers, a tidal ledge, a submerged bar and small islands.
    for cx, cz, a, b, rise in [
        (-11, -2, 4, 7, 7),
        (11, -4, 4, 8, 7),
        (14, 10, 6, 7, 7),
        (6, 17, 2, 3, 8.1),
        (-7, 12, 2.7, 3.8, 9.4),
        (-11, 9, 4, 3, 6.6),
        (0, 6, 2, 3, 4.6),
        (4, 1, 2, 3, 6.2),
        (-4, 0, 2, 3, 7.4),
        (-1, 38, 6, 8, 11),
        (-18, 52, 10, 12, 14),
        (-24, 24, 11, 13, 19),
        (30, 27, 13, 12, 24),
        (-57, 48, 17, 20, 27),
        (45, 62, 15, 9, 26),
        (72, 43, 24, 23, 24),
        (-96, 61, 17, 17, 24),
    ]:
        h += rise * bump(cx, cz, a, b)
    h = np.maximum(h, 48)
    h -= 25 * bump(1, 95, 27, 18)
    h = np.where((z > 5) & (z < 11) & (np.abs(x) < 6), np.maximum(h, 60 + detail), h)
    # Keep a clear launch path at the lip and a deep plunge pool.
    h = np.where((np.abs(x) <= 5) & (z >= -12) & (z < 1), 56 + detail, h)
    top = np.floor(h).astype(int)
    water = np.full_like(top, SEA)
    # Lake water crosses a sequence of drops in the upper river.
    course = (11 * np.sin((-z - 13) / 17.0) + 4 * np.sin((-z - 13) / 6.0)) * smooth(
        (-z - 12) / 20.0
    )
    valley = np.abs(x - course)
    lake = ((x + 6) / 36) ** 2 + ((z + 152) / 29) ** 2 + 0.12 * rough(17, 3)
    river = (z <= -13) & (z >= -164) & (valley < 4.6 + 1.4 * rough(16))
    stage = 175 + sum(
        (z <= p) * v for p, v in [(-32, 4), (-53, 7), (-83, 4), (-99, 3), (-118, 3)]
    )
    lake_bed = (lake < 1) & (z < -118)
    basin = river | lake_bed
    banks = (z <= -13) & (z > -190) & ((valley < 13) | (lake < 1.4))
    top = np.where(banks, np.maximum(top, stage + 1), top)
    top = np.where(basin, stage - 3 - (np.maximum(0, 1 - lake) * 8).astype(int), top)
    water = np.where(basin, stage, water)
    # Keep the mouth open through the front edge of the lip.
    top = np.where((z == -13) & (np.abs(x) <= 3), 172, top)
    water = np.where((z == -13) & (np.abs(x) <= 3), 175, water)
    # One smaller branch falls down shelves toward the main pool.
    branch = (x >= -20) & (x <= -18) & (z >= -37) & (z < -7)
    top = np.where(branch, np.minimum(top, 171 - ((z + 37) // 6) * 14), top)
    water = np.where(branch, top + 2, water)
    top = np.clip(top, 12, 291)
    # Beyond the inlet, make room for a beach, a stream, forest and the lab.
    reef = (np.abs(x) < 19) & (z > -12) & (z < 25)
    beach = (np.abs(top - SEA) <= 3) & (rough(16, 7) > 0.03) & ~reef
    gravel = (np.abs(top - SEA) <= 2) & ~beach
    steep = np.maximum(*[np.abs(v) for v in np.gradient(top)]) > 1.75
    wet = top < water
    cliff = steep | ((rough(12, 11) > 0.29) & (top > 68)) | wet
    grass = ~cliff & ~wet & ~beach & ~gravel
    # Keep construction memory bounded to one byte per block.
    world = np.zeros((length, 384, width), dtype=np.uint8)
    world[:, 0, :] = BLOCK["bedrock"]
    base_rock = detail + rough(8, 5)
    rough_slope = rough(13, 93)
    rock_phase = x * 0.14 + z * 0.17
    for y in range(-63, int(max(top.max(), water.max()))):
        diff = top - y
        rock = np.sin(rock_phase + y * 0.76) + base_rock
        stone = np.where(
            rock > 0.97, BLOCK["andesite"], np.where(rock < -0.95, BLOCK["tuff"], STONE)
        )
        face = (np.abs(x) < 71) & (z > -49) & (z < 15) & (y >= 60)
        strata = np.sin(y * 0.32 + x * 0.067 + rough_slope) + 0.92 * base_rock
        stone = np.where(face & (strata < -0.54), BLOCK["tuff"], stone)
        stone = np.where(face & (strata > 1.42), BLOCK["mossy_cobblestone"], stone)
        material = np.where((diff > 5) & ~face, STONE, stone)
        material = np.where(grass & (diff <= 3), BLOCK["dirt"], material)
        material = np.where(grass & (diff == 1), BLOCK["grass_block"], material)
        material = np.where((diff <= 2) & beach, BLOCK["sand"], material)
        material = np.where((diff <= 2) & gravel, BLOCK["gravel"], material)
        material = np.where(
            (diff == 1) & wet & (top > 50) & (rock > -0.4), BLOCK["sand"], material
        )
        material = np.where(
            (diff == 1) & cliff & ~wet & (rock > 0.62), BLOCK["moss_block"], material
        )
        material = np.where(reef & (diff <= 3) & (top >= 60), stone, material)
        material = np.where(
            reef & (diff == 1) & (top > 63) & (rock > 0.4),
            BLOCK["moss_block"],
            material,
        )
        material = np.where((diff == 1) & (top > 246), BLOCK["snow_block"], material)
        world[:, y + 64, :] = np.where(
            diff > 0,
            BLOCK["deepslate"] if y < 0 else material,
            np.where(water > y, WATER, AIR),
        )

    def box(a, b, block, replace=False):
        x0, y0, z0 = a
        x1, y1, z1 = b
        a = world[
            max(z0 - back, 0) : max(z1 - back + 1, 0),
            max(y0 + 64, 0) : max(y1 + 65, 0),
            max(x0 - left, 0) : max(x1 - left + 1, 0),
        ]
        if replace:
            a.fill(BLOCK[block])
        else:
            a[a == AIR] = BLOCK[block]

    # Cut walkable galleries behind the curtain and a flooded cave below it.
    for i in range(54):
        xx = int(5 * math.sin(i * 0.19))
        yy = 65 + int(2 * math.sin(i * 0.09))
        zz = -11 - i
        r = 3 + int(2 * math.sin(i * 0.27))
        for j in range(-r, r + 1):
            ceil = yy + int(math.sqrt(max(0, r * r - j * j))) + 2
            box((xx + j, yy, zz), (xx + j, ceil, zz), "air", True)
            if i > 12:
                box((xx + j, yy - 2, zz), (xx + j, yy - 1, zz), "water", True)
        if i in (14, 31, 47):
            box((xx, yy - 3, zz), (xx, yy - 3, zz), "sea_lantern", True)
    # Ground cover and mixed, irregular native trees.
    for iz, ix in zip(*np.where(grass & (top < 224) & (rng.random(top.shape) < 0.21))):
        y = int(top[iz, ix])
        world[iz, y + 64, ix] = BLOCK[
            rng.choice(
                ["fern", "short_grass", "short_grass", "azure_bluet", "fern", "fern"]
            )
        ]
    for iz, ix in zip(
        *np.where(wet & (top > 53) & (top < SEA - 1) & (rng.random(top.shape) < 0.087))
    ):
        world[iz, int(top[iz, ix]) + 64, ix] = BLOCK["seagrass"]
    forest = (grass | ((top > 65) & (top < 190) & (rough(8, 6) > 0.02))) & ~wet
    forest &= ~((np.abs(x) < 7) & (z > -40) & (z < 6))
    for iz, ix in zip(
        *np.where(forest & (top < 222) & (rng.random(top.shape) < 0.063))
    ):
        if min(ix, iz, width - ix, length - iz) < 5:
            continue
        px, pz, y = int(x[iz, ix]), int(z[iz, ix]), int(top[iz, ix])
        if np.any(world[iz, y + 65 : y + 70, ix] != AIR):
            continue
        log = rng.choice(["spruce", "spruce", "spruce", "oak", "dark_oak"])
        pine = log == "spruce"
        tall = int(rng.integers(8, 20) if pine else rng.integers(5, 11))
        box((px, y, pz), (px, y + tall - 1, pz), log + "_log", True)
        for layer in range(tall * 2 // 3 if pine else 5):
            radius = (
                1 + (layer // 2) % 2 + layer // 6
                if pine
                else min(3, 1 + layer, 6 - layer)
            )
            if pine and layer % 3 == 0:
                radius = max(0, radius - 1)
            cy = y + tall - layer
            for dz in range(-radius, radius + 1):
                w = int(math.sqrt(max(0, (radius + 0.35) ** 2 - dz**2)))
                box((px - w, cy, pz + dz), (px + w, cy, pz + dz), log + "_leaves")
    return world, left, back


def packing(indices, bits):
    per = 64 // bits
    flat = np.asarray(indices, dtype=np.uint64).reshape(-1)
    if len(flat) % per:
        flat = np.pad(flat, (0, per - len(flat) % per))
    shifts = np.arange(per, dtype=np.uint64) * bits
    words = np.bitwise_or.reduce(flat.reshape(-1, per) << shifts, axis=1)
    return n.LongArray(words.view(np.int64))


def block_state(key):
    full = "minecraft:" + key
    if key.endswith("_leaves"):
        return n.Compound(
            {
                "id": n.String(full),
                "properties": n.Compound(
                    distance=n.String("1"),
                    persistent=n.String("true"),
                    waterlogged=n.String("false"),
                ),
            }
        )
    return n.Compound({"": n.String(full)})


def section(blocks, y, biome):
    ids, indices = np.unique(blocks.reshape(-1), return_inverse=True)
    names = [NAMES[i] for i in ids]
    if any(name.endswith("_leaves") for name in names):
        palette = n.List[n.Compound]([block_state(v) for v in names])
    else:
        palette = n.List[n.String]([n.String("minecraft:" + v) for v in names])
    states = n.Compound(palette=palette)
    if len(ids) > 1:
        states["data"] = packing(indices, max(4, (len(ids) - 1).bit_length()))
    return n.Compound(
        Y=n.Byte(y),
        block_states=states,
        biomes=n.Compound(palette=n.List[n.String]([n.String("minecraft:" + biome)])),
    )


def encode(blocks, cx, cz):
    # Horizon 26.4.1 stores block states as strings or id/properties compounds.
    # Rebuild light in the engine, including the cave mouths below the cliff.
    def tops(mask):
        return packing(384 - np.argmax(mask[:, ::-1, :], axis=1), 9)

    surface = blocks != AIR
    moving = surface & ~np.isin(
        blocks,
        [
            BLOCK[k]
            for k in ("fern", "short_grass", "azure_bluet", "dandelion", "poppy")
        ],
    )
    floors = moving & ~np.isin(blocks, [WATER, BLOCK["seagrass"]])
    maps = n.Compound(
        WORLD_SURFACE=tops(surface),
        MOTION_BLOCKING=tops(moving),
        MOTION_BLOCKING_NO_LEAVES=tops(moving & ~np.isin(blocks, LEAF)),
        OCEAN_FLOOR=tops(floors),
    )
    biome = "old_growth_spruce_taiga" if cz < 0 else "lukewarm_ocean"
    sections = n.List[n.Compound](
        [
            section(blocks[:, y * 16 : y * 16 + 16, :].transpose(1, 0, 2), y - 4, biome)
            for y in range(24)
        ]
    )
    tag = n.File(
        {
            "DataVersion": n.Int(5141),
            "xPos": n.Int(cx),
            "zPos": n.Int(cz),
            "yPos": n.Int(-4),
            "InhabitedTime": n.Long(0),
            "LastUpdate": n.Long(0),
            "status": n.String("minecraft:full"),
            "isLightOn": n.Byte(0),
            "Heightmaps": maps,
            "sections": sections,
            "block_entities": n.List[n.Compound](),
            "block_ticks": n.List[n.Compound](),
            "fluid_ticks": n.List[n.Compound](),
            "PostProcessing": n.List[n.List]([n.List[n.Short]() for _ in range(24)]),
            "structures": n.Compound(starts=n.Compound(), References=n.Compound()),
        }
    )
    buffer = io.BytesIO()
    tag.write(buffer)
    return zlib.compress(buffer.getvalue(), 3)


def create(target):
    target.mkdir(exist_ok=False, parents=True)
    region = target / "dimensions" / "minecraft" / "overworld" / "region"
    region.mkdir(parents=True)
    world, left, back = landscape()
    chunks = {}
    for z in range(0, world.shape[0], 16):
        for x in range(0, world.shape[2], 16):
            cx, cz = (x + left) // 16, (z + back) // 16
            key = (cx // 32, cz // 32)
            slot = (cx % 32) + 32 * (cz % 32)
            chunks.setdefault(key, {})[slot] = encode(
                world[z : z + 16, :, x : x + 16], cx, cz
            )
    for (rx, rz), entries in chunks.items():
        data = bytearray(8192)
        for slot, encoded in sorted(entries.items()):
            count = (len(encoded) + 5 + 4095) // 4096
            struct.pack_into(">I", data, 4 * slot, len(data) // 4096 * 256 + count)
            data.extend(struct.pack(">IB", len(encoded) + 1, 2))
            data.extend(encoded)
            data.extend(bytes(-len(data) % 4096))
        (region / f"r.{rx}.{rz}.mca").write_bytes(data)
    print("Created", sum(len(s) for s in chunks.values()), "chunks in", target)
    print("Overworld at", ORIGIN, "main fall", LIP, "sea", SEA)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "target", type=Path, help="new save folder in an isolated instance"
    )
    create(parser.parse_args().target)

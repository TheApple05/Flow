"""Build Flow's standalone vanilla-block field site in a NEW world folder.

Uses nbtlib 2.0.4 and NumPy. Writes original terrain only, without copying
game resources or an existing player's save. Includes fresh 26.4.1 metadata.
"""

import argparse
import gzip
import hashlib
import io
import json
import math
import struct
import zlib
from pathlib import Path

import nbtlib as n
import numpy as np
from flow_cove_sites import SITE_VIEWS, build_sites

SEED = 743712
SEA = 63
ORIGIN = (-16, SEA, -12)
LIP = (0, 175, -11)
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
    "dark_oak_planks",
    "prismarine_bricks",
    "amethyst_block",
    "tinted_glass",
    "sandstone",
    "smooth_stone",
    "dark_prismarine",
    "chiseled_stone_bricks",
    "blue_terracotta",
    "copper_block",
    "cut_copper",
    "iron_block",
    "white_concrete",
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


def landscape(relief=None):
    # z, y, x. A single sea-level datum connects all nine sites.
    left, back, width, length = -160, -224, 320, 352
    z, x = np.mgrid[back : back + length, left : left + width]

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
    # A deep trench, a storm-facing reef and a warm shallow comparison bay.
    h -= 88 * bump(1, 93, 22, 23)
    h += 9 * bump(55, 35, 22, 12) + 5 * rough(6, 43) * bump(54, 35, 21, 13)
    atoll = np.hypot((x + 87) / 21.0, (z - 82) / 17.0) + 0.094 * rough(7, 18)
    shallows = smooth((1.58 - atoll) / 0.45)
    h = (
        h * (1.0 - shallows)
        + (58 + 1.55 * rough(5, 17) + 8 * np.exp(-(((atoll - 0.99) / 0.24) ** 2)))
        * shallows
    )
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
    # A spring-fed tributary runs into Mirror Lake. Cut both banks into
    # the slope so the shallow gravel changes gradually into rainforest.
    creek = np.abs(z + 151 + 5.4 * np.sin((x + 46) / 10) + 1.94 * np.sin(x / 4))
    stage = 196 + np.maximum(0, (-x - 40) // 12)
    channel = (x >= -113) & (x <= -33) & ~lake_bed
    shelf = stage + 1 + np.floor(np.maximum(creek - 4, 0) * 0.44 + detail / 2)
    blend = smooth((16 - creek) / 10) * channel
    top = np.rint(top * (1 - blend) + shelf * blend).astype(int)
    stream = channel & (creek < 2.21 + 0.71 * rough(5, 26))
    top = np.where(stream, stage - 1 - (rough(4, 21) > 0.15), top)
    water = np.where(stream, stage, water)
    top = np.where((x < -113) & (x >= -117) & (creek < 4), np.maximum(top, 203), top)
    # Keep the mouth open through the front edge of the lip.
    top = np.where((z == -13) & (np.abs(x) <= 3), 172, top)
    water = np.where((z == -13) & (np.abs(x) <= 3), 175, water)
    # One smaller branch falls down shelves toward the main pool.
    branch = (x >= -20) & (x <= -18) & (z >= -37) & (z < -7)
    top = np.where(branch, np.minimum(top, 171 - ((z + 37) // 6) * 14), top)
    water = np.where(branch, top + 2, water)
    # Two plateaux connected to the coast. The dam faces the sea across a
    # low valley. The eastern laboratory is cut into the other headland.
    for px, pz, wh, dh, floor in [
        (-96, 18, 22, 15, 68),
        (104, 19, 19, 15, 71),
        (34, -151, 11, 18, 197),
    ]:
        distance = np.maximum(np.abs(x - px) - wh, np.abs(z - pz) - dh)
        mix = smooth((15 - distance) / 15)
        if px == 34:
            mix *= smooth((x - 21) / 6)
        top = np.rint(top * (1.0 - mix) + floor * mix).astype(int)
    top = np.clip(top, -52, 291)
    # Keep every block under the original cameras, including the seeded
    # vegetation. Outside those sites, open the headlands gradually into the
    # unedited terrain. Paint the new hills using exactly the same strata.
    original = paint(top, water, stream, atoll, left, back)
    if relief is None:
        return original, left, back

    pad = 80
    core = np.s_[pad:-pad, pad:-pad]
    land, inner = headlands(top, relief)
    water = np.pad(water, pad, constant_values=SEA)
    stream = np.pad(stream, pad)
    atoll = np.pad(atoll, pad, constant_values=2)
    left -= pad
    back -= pad
    world = paint(land, water, stream, atoll, left, back, inner)
    # Transpose to (z, x, y) for a column mask. No world-sized int64 index.
    target = world.transpose(0, 2, 1)[core]
    keep = inner[core]
    target[keep] = original.transpose(0, 2, 1)[keep]
    return world, left, back


def headlands(top, relief):
    """Taper the high pass northwards and the two headlands into the sea."""
    if relief.shape != (544, 512) or top.shape != (352, 320):
        raise ValueError("wrong natural or authored footprint")
    # Leave the outer survey chunk untouched for boundary comparisons.
    natural = relief[16:-16, 16:-16].astype(float)
    length, width = natural.shape
    z, x = np.mgrid[-304:-304 + length, -240:-240 + width]

    def taper(t):
        t = np.clip(t, 0., 1.)
        return t * t * (3. - 2. * t)

    side = taper((np.abs(x + .5) - 137) / 93)
    north = taper((-z - 200) / 94)
    south = taper((z - 111) / 86)
    w = 1. - (1. - side) * (1. - north) * (1. - south)
    shoulder = 4. * w * (1. - w)
    old = np.pad(top, 80, mode="edge")
    # Keep ridgelines irregular in plan as well as in elevation. Perturb
    # the blend only in the pass. Match stock exactly at the outside.
    w += .185 * shoulder * noise(x, z, 49, SEED + 502)
    ridges = (15 * noise(x, z, 25, SEED + 503)
              + 6 * noise(x, z, 12, SEED + 504)
              + 2 * noise(x, z, 4, SEED + 505))
    # A western rock spur and eastern bay leave a wide sailing channel.
    ridges += 14 * np.exp(-((x + 91) / 22) ** 2 - ((z - 154) / 34) ** 2)
    ridges -= 10 * np.exp(-((x - 85) / 27) ** 2 - ((z - 149) / 21) ** 2)
    level = old * (1 - w) + natural * w + shoulder * ridges
    return np.rint(level).astype(int), w == 0


def paint(top, water, stream, atoll, left, back, inner=None):
    length, width = top.shape
    z, x = np.mgrid[back:back + length, left:left + width]
    rng = np.random.default_rng(SEED)

    def rough(scale, k=0):
        return noise(x, z, scale, SEED + 192373 * k)

    detail = rough(3, 9) + 0.47 * rough(1, 10)
    # Beyond the inlet, make room for a beach, a stream, forest and the lab.
    reef = (np.abs(x) < 19) & (z > -12) & (z < 25)
    beach = ((np.abs(top - SEA) <= 3) & (rough(16, 7) > 0.03) & ~reef) | (atoll < 1.33)
    gravel = ((np.abs(top - SEA) <= 2) & ~beach) | stream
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
    outside = True if inner is None else ~inner
    # Ground cover and mixed, irregular native trees.
    for iz, ix in zip(*np.where(outside & grass & (top < 224) & (rng.random(top.shape) < 0.21))):
        y = int(top[iz, ix])
        world[iz, y + 64, ix] = BLOCK[
            rng.choice(
                ["fern", "short_grass", "short_grass", "azure_bluet", "fern", "fern"]
            )
        ]
    for iz, ix in zip(
        *np.where(outside & wet & (top > 53) & (top < SEA - 1) & (rng.random(top.shape) < 0.087))
    ):
        world[iz, int(top[iz, ix]) + 64, ix] = BLOCK["seagrass"]
    forest = (grass | ((top > 65) & (top < 190) & (rough(8, 6) > 0.02))) & ~wet
    forest &= ~((np.abs(x) < 7) & (z > -40) & (z < 6))
    for iz, ix in zip(
        *np.where(outside & forest & (top < 222) & (rng.random(top.shape) < 0.063))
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
    if inner is None:
        build_sites(box, world, left, back, top, BLOCK)
    return world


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


def load_climate(path, relief):
    """Match the sea-level climate survey to its exact terrain survey."""
    if relief is None:
        raise ValueError("the sea climate needs its matching relief grid")
    record = json.loads(path.with_name("climate.json").read_bytes())
    heights = json.loads(relief.with_name("relief.json").read_bytes())
    data = gzip.decompress(path.read_bytes())
    names = record["palette"]
    if (record["source"] != heights["sha256"] or record["y"] != SEA
            or record["shape"] != [544, 512] or len(data) != 544 * 512
            or hashlib.sha256(data).hexdigest() != record["sha256"]
            or max(data) >= len(names) or len(set(names)) != len(names)
            or not all(s.startswith("minecraft:") for s in names)):
        raise ValueError("wrong climate survey or biome palette")
    ids = np.frombuffer(data, dtype=np.uint8).reshape(544, 512)
    return np.asarray(names, dtype=object)[ids]


def coast_climate(world, left, back, stock):
    """Replace chunk-wide water colors with geographic bands inside the new shore."""
    length, _, width = world.shape
    z, x = np.mgrid[back:back + length, left:left + width]
    if (left, back, length, width) != (-240, -304, 512, 480):
        raise ValueError("climate grid needs the extended headlands")
    field = stock[16:-16, 16:-16].copy()
    # Preserve the surveyed ocean at the perimeter, including the irregular
    # islands and cold-water inlets. The temperature rises along the shelf.
    swell = noise(x, z, 31, SEED + 88)
    chop = noise(x, z, 9, SEED + 89)
    warp = 0.16 * swell + 0.055 * chop
    inlet = np.hypot((x + 12) / 173., (z - 17) / 134.) - warp
    abyss = np.hypot((x + 5 + 8 * swell) / 37., (z - 94) / 56.) - warp
    lagoon = np.hypot((x + 85 + 5 * swell) / 36., (z - 80) / 24.) + warp
    # Look below the waves, so a protruding rock or a dock above the
    # waterline cannot turn a patch of deep ocean into a turquoise pool.
    shallow = ~np.isin(world[:, 64 + SEA - 14, :], [WATER, BLOCK["seagrass"]])
    deep = world[:, 64 + SEA - 28, :] == WATER
    field[inlet < 1.0] = "minecraft:ocean"
    field[(inlet < .69) | ((inlet < .89) & shallow) | (lagoon < 1.38)] = "minecraft:lukewarm_ocean"
    field[(abyss < 1.12) & deep] = "minecraft:deep_ocean"
    field[(lagoon < 1.) & shallow] = "minecraft:warm_ocean"
    # The upper valley and its springs are still spruce forest. Follow the
    # shore contours across the former Z=0 biome boundary.
    forest = np.hypot(x / 176., (z + 119) / 139.) + .75 * warp
    dry = ~np.isin(world[:, 64 + SEA - 1, :], [AIR, WATER, BLOCK["seagrass"]])
    field[((forest < 1.) & (dry | (z < -9 + 7 * swell))) |
          ((inlet < .83) & dry & (z < 58 + 13 * swell))] = "minecraft:old_growth_spruce_taiga"
    return field


def column_biomes(plane):
    # Native 26.4 uses one entry for each block, in the same order as block
    # states. Reuse the XZ field up the column so a dive keeps the local tint.
    names, indices = np.unique(plane, return_inverse=True)
    result = n.Compound(palette=n.List[n.String]([n.String(k) for k in names]))
    if len(names) > 1:
        result["data"] = packing(np.tile(indices.ravel(), 16), (len(names) - 1).bit_length())
    return result


def section(blocks, y, biomes):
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
        biomes=biomes,
    )


def encode(blocks, cx, cz, climate=None):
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
    if climate is None:
        # Preserve the first two showcase recipes for matched comparisons.
        if cz >= 4 and -8 <= cx <= -4:
            biome = "warm_ocean"
        elif cz >= 4 and -2 <= cx <= 2:
            biome = "deep_ocean"
        else:
            biome = "old_growth_spruce_taiga" if cz < 0 else "lukewarm_ocean"
        biomes = n.Compound(palette=n.List[n.String]([n.String("minecraft:" + biome)]))
    else:
        biomes = column_biomes(climate)
    sections = n.List[n.Compound](
        [
            section(blocks[:, y * 16 : y * 16 + 16, :].transpose(1, 0, 2), y - 4, biomes)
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


def metadata(target):
    """Author public, player-free save metadata. No local session is copied."""

    def write(path, value):
        buf = io.BytesIO()
        value.write(buf)
        path.write_bytes(gzip.compress(buf.getvalue(), mtime=0))

    data = target / "data" / "minecraft"
    data.mkdir(parents=True)
    version = n.Int(5141)
    world = n.Compound(
        {
            "DataVersion": version,
            "LevelName": n.String("Flow · Cascade Cove"),
            "allowCommands": n.Byte(1),
            "GameType": n.Int(1),
            "Time": n.Long(0),
            "LastPlayed": n.Long(0),
            "initialized": n.Byte(1),
            "version": n.Int(19133),
            "Version": n.Compound(
                Id=version,
                Name=n.String("26.4.1"),
                Series=n.String("main"),
                Snapshot=n.Byte(0),
            ),
            "spawn": n.Compound(
                dimension=n.String("minecraft:overworld"),
                pos=n.IntArray([-9, 69, 8]),
                yaw=n.Float(-145),
                pitch=n.Float(-12),
            ),
            "difficulty_settings": n.Compound(
                difficulty=n.String("normal"), locked=n.Byte(0), hardcore=n.Byte(0)
            ),
            "DataPacks": n.Compound(
                Enabled=n.List[n.String]([n.String("vanilla")]),
                Disabled=n.List[n.String](),
            ),
        }
    )
    write(target / "level.dat", n.File({"Data": world}))
    dimensions = n.Compound()
    for key, preset in [
        ("overworld", "overworld"),
        ("the_nether", "nether"),
        ("the_end", "end"),
    ]:
        ident = n.String("minecraft:" + key)
        biome = n.Compound(
            type=n.String(
                "minecraft:the_end" if key == "the_end" else "minecraft:multi_noise"
            )
        )
        if key != "the_end":
            biome["preset"] = n.String("minecraft:" + preset)
        dimensions[str(ident)] = n.Compound(
            type=ident,
            generator=n.Compound(
                biome_source=biome,
                settings=n.String("minecraft:" + preset),
                type=n.String("minecraft:noise"),
            ),
        )
    files = {
        "world_gen_settings": n.Compound(
            seed=n.Long(SEED),
            generate_structures=n.Byte(1),
            bonus_chest=n.Byte(0),
            dimensions=dimensions,
        ),
        "game_rules": n.Compound({"minecraft:respawn_radius": n.Int(0)}),
        "world_clocks": n.Compound(
            {"minecraft:overworld": n.Compound(total_ticks=n.Long(3600))}
        ),
        "weather": n.Compound(
            clear_weather_time=n.Int(6000),
            raining=n.Byte(0),
            thundering=n.Byte(0),
            rain_time=n.Int(1),
            thunder_time=n.Int(1),
        ),
    }
    for key, value in files.items():
        write(data / (key + ".dat"), n.File({"data": value, "DataVersion": version}))


def load_relief(path):
    raw = gzip.decompress(path.read_bytes())
    record = json.loads(path.with_name("relief.json").read_bytes())
    if (record["seed"] != SEED or record["region"] != [-16, -20, 16, 14]
            or hashlib.sha256(raw).hexdigest() != record["sha256"]):
        raise ValueError("relief survey does not match")
    height = np.frombuffer(raw, dtype="<i2").reshape((544, 512))
    if height.min() <= -64 or height.max() >= 300:
        raise ValueError("unusable elevation data")
    return height


def create(target, relief=None, climate=None):
    target.mkdir(exist_ok=False, parents=True)
    metadata(target)
    region = target / "dimensions" / "minecraft" / "overworld" / "region"
    region.mkdir(parents=True)
    world, left, back = landscape(load_relief(relief) if relief is not None else None)
    colors = None
    if climate is not None:
        colors = coast_climate(world, left, back, load_climate(climate, relief))
    chunks = {}
    for z in range(0, world.shape[0], 16):
        for x in range(0, world.shape[2], 16):
            cx, cz = (x + left) // 16, (z + back) // 16
            key = (cx // 32, cz // 32)
            slot = (cx % 32) + 32 * (cz % 32)
            chunks.setdefault(key, {})[slot] = encode(
                world[z : z + 16, :, x : x + 16], cx, cz,
                colors[z:z + 16, x:x + 16] if colors is not None else None,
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
    marker = target / "horizon-mod-data" / "flow" / "showcase.bin"
    marker.parent.mkdir(parents=True)
    marker.write_bytes(b"FCOVE\x01")
    for name, view in SITE_VIEWS.items():
        print(name, *view[0])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "target", type=Path, help="new save folder in an isolated instance"
    )
    parser.add_argument("--relief", type=Path, help="stock survey relief.i16.gz")
    parser.add_argument("--climate", type=Path, help="matching climate.u8.gz")
    args = parser.parse_args()
    create(args.target, args.relief, args.climate)

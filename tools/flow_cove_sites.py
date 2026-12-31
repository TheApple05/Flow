"""Fixed landmarks built with ordinary blocks on the Flow showcase terrain.

Each view is a player position followed by a look-at point in world blocks.
Never run construction over an existing save. The callback operates on the
new in-memory terrain before it is encoded.
"""

import math

SITE_VIEWS = {
    "cove": ((0, 68, 14), (0, 69, -7)),
    "creek": ((-84, 204, -151), (-72, 199, -147)),
    "lake": ((17, 201, -165), (1, 196, -138)),
    "abyss": ((0, 56, 88), (0, -29, 94)),
    "storm": ((54, 82, 79), (50, 61, 90)),
    "caverns": ((4, 67, -24), (1, 66, -34)),
    "dam": ((-91, 81, 33), (-98, 68, 18)),
    "lab": ((104, 84, 29), (104, 72, 18)),
    "lagoon": ((-85, 67, 83), (-76, 62, 71)),
}
DAM = (-110, 65, 10, -82, 72, 26)
GATE = (-99, 68, 16, -99, 70, 20)
TANK = (99, 71, 16, 109, 78, 20)


def build_sites(box, world, left, back, top, blocks):
    def fill(x, y, z, xx, yy, zz, name):
        assert 0 <= x - left <= xx - left < world.shape[2]
        assert 0 <= z - back <= zz - back < world.shape[0]
        assert -64 <= y <= yy < 320
        box((x, y, z), (xx, yy, zz), name, True)

    def one(x, y, z, name):
        fill(x, y, z, x, y, z, name)

    def house(x, y, z, wall, roof):
        # Leave a walkable door and two opposing windows at standing height.
        fill(x - 3, y, z - 3, x + 3, y + 9, z + 3, "air")
        fill(x - 2, y, z - 2, x + 2, y, z + 2, "cobblestone")
        fill(x - 2, y + 1, z - 2, x + 2, y + 3, z + 2, wall)
        fill(x - 1, y + 1, z - 1, x + 1, y + 3, z + 1, "air")
        for dx in [-2, 2]:
            for dz in [-2, 2]:
                fill(x + dx, y + 1, z + dz, x + dx, y + 3, z + dz, "spruce_log")
            one(x + dx, y + 2, z, "glass")
        fill(x, y + 1, z + 2, x, y + 2, z + 2, "air")
        for i in range(4):
            fill(x - 3 + i, y + 4 + i, z - 3, x + 3 - i, y + 4 + i, z + 3, roof)
        fill(x + 1, y + 5, z - 1, x + 1, y + 8, z - 1, "bricks")
        one(x, y + 1, z - 1, "lantern")
        for dx in [-1, 1]:
            one(x + dx, y + 2, z + 2, "glass")

    # A working gate exactly matches the rectangular controller's limits.
    # Open it along X. Five blocks of water can pass side by side.
    fill(-117, 68, 4, -75, 113, 32, "air")
    fill(-116, 54, 4, -76, 66, 32, "stone")
    fill(-116, 67, 4, -76, 67, 32, "grass_block")
    fill(-115, 67, 6, -100, 70, 30, "stone")
    fill(-115, 71, 6, -100, 71, 30, "grass_block")
    fill(-110, 68, 10, -100, 70, 26, "water")
    fill(-110, 71, 10, -100, 72, 26, "air")
    fill(-110, 67, 10, -100, 67, 26, "gravel")
    fill(-98, 65, 10, -82, 73, 26, "air")
    fill(-98, 64, 10, -82, 64, 26, "grass_block")
    fill(-99, 65, 9, -99, 71, 27, "stone_bricks")
    fill(-98, 65, 16, -82, 65, 20, "gravel")
    for z in (10, 15, 21, 26):
        fill(-99, 67, z, -98, 72, z, "polished_andesite")
        one(-98, 73, z, "lantern")
    fill(-99, 71, 16, -99, 71, 20, "stripped_spruce_log")
    fill(*GATE, "spruce_planks")
    for i, (x, z) in enumerate([(-93, 12), (-86, 13), (-86, 24)]):
        house(
            x,
            65,
            z,
            ["birch_planks", "oak_planks", "birch_planks"][i],
            "dark_oak_planks",
        )
    # A shaded spillway below the village and a view across the reservoir.
    for z in range(28, 51):
        y = max(63, 67 - (z - 28) // 4)
        fill(-96, y, z, -93, 119, z, "air")
        fill(-96, y - 2, z, -93, y - 1, z, "water")
        fill(-96, y - 3, z, -93, y - 3, z, "gravel")
    fill(-97, 67, 31, -92, 67, 33, "spruce_planks")
    for x in [-97, -92]:
        for z in [31, 33]:
            fill(x, 66, z, x, 68, z, "spruce_log")
            one(x, 69, z, "lantern")

    # Mirror Lake village, a long pier and a lantern-lined footpath.
    fill(26, 197, -168, 42, 229, -133, "air")
    for j, (x, z) in enumerate([(34, -162), (34, -151), (36, -140)]):
        house(
            x,
            197,
            z,
            "spruce_planks",
            ["dark_oak_planks", "oxidized_copper", "dark_oak_planks"][j],
        )
    fill(28, 196, -168, 29, 196, -133, "gravel")
    fill(16, 196, -154, 29, 196, -151, "spruce_planks")
    fill(16, 197, -154, 29, 204, -151, "air")
    for x in (16, 21, 26):
        for z in (-154, -151):
            fill(x, 188, z, x, 197, z, "spruce_log")
            one(x, 198, z, "lantern")

    # A gravel bottom, three small riffles and a mossy stepping-stone path.
    for i in range(-108, -44):
        z = round(-151 - 5.4 * math.sin((i + 46) / 10) - 1.94 * math.sin(i / 4))
        h = int(top[z - back, i - left])
        if i % 11 == 0:
            fill(i, h - 1, z, i, h + 1, z, "mossy_cobblestone")
        if i % 5 == 0:
            one(i, h - 1, z, "gravel")
        if i == -68:
            for j in range(-5, 6, 2):
                one(i, 197, z + j, "andesite")
    # Crystal Caverns. Non-spherical vaults and different water levels
    # leave islands of air alongside a small subterranean stream.
    for i in range(84):
        x = round(7 * math.cos(i * 0.088) - i * 0.42)
        z = -20 - i
        floor = 62 - i // 17
        radius = round(6.4 + 2.6 * math.cos(i * 0.15))
        for j in range(-radius, radius + 1):
            cap = math.floor(1.55 * math.sqrt(radius**2 - j * j))
            fill(x + j, floor, z, x + j, floor + cap + 2, z, "air")
            if abs(j) <= 2:
                fill(x + j, floor - 2, z, x + j, floor, z, "water")
            elif abs(j) >= radius - 1 and i % 3 == 1:
                fill(x + j, floor, z, x + j, floor + 1 + (i % 4), z, "calcite")
            if j % 4 == 2 and i % 7 == 0 and cap >= 6:
                fill(x + j, floor + cap, z, x + j, floor + cap + 2, z, "amethyst_block")
            if i % 10 == 0 and abs(j) == radius - 2:
                one(x + j, floor - 1, z, "sea_lantern")
                one(x + j, floor, z, "amethyst_block")
        if i % 18 == 3:
            one(x, floor - 3, z, "sea_lantern")

    # The laboratory's sealed central manometer uses the basin controls.
    # Transparent sides make a pressure response visible from the deck.
    fill(85, 71, 5, 123, 128, 33, "air")
    fill(86, 70, 6, 122, 70, 32, "smooth_stone")
    fill(87, 70, 7, 121, 70, 31, "polished_deepslate")
    fill(98, 70, 15, 110, 79, 21, "glass")
    fill(98, 70, 15, 110, 70, 21, "white_concrete")
    fill(*TANK, "air")
    fill(99, 71, 16, 103, 74, 20, "water")
    fill(104, 71, 16, 104, 75, 20, "cut_copper")
    for y in range(71, 80):
        for z in (15, 21):
            for x in (98, 110):
                one(x, y, z, "blue_terracotta" if y % 2 else "white_concrete")
    for xa, stone in [(88, "gravel"), (113, "sand"), (92, "stone"), (117, "clay")]:
        fill(xa, 70, 13, xa + 3, 71, 25, "stone_bricks")
        fill(xa + 1, 70, 14, xa + 2, 70, 24, stone)
        fill(xa + 1, 71, 14, xa + 2, 71, 24, "water")
        fill(xa, 71, 19, xa + 3, 71, 19, "iron_block")
        one(xa, 72, 13, "lantern")
        one(xa + 3, 72, 25, "lantern")
    for x in range(87, 122, 4):
        for z in (7, 30):
            one(x, 70, z, "sea_lantern")
    for x in (89, 119):
        for z in (8, 29):
            fill(x, 71, z, x, 80, z, "polished_andesite")
            one(x, 81, z, "sea_lantern")
    for z in (8, 29):
        fill(89, 80, z, 119, 80, z, "oxidized_copper")
    # Two east-facing hoods give the player a sheltered water surface.
    fill(89, 80, 9, 95, 80, 28, "tinted_glass")
    fill(113, 80, 9, 119, 80, 28, "tinted_glass")

    # Stone ledges on the waterfall face. Carve a fold into the center of
    # the free drop and break up the straight walls with native overhangs.
    for y in range(73, 169):
        offset = round(1.6 * math.sin(y * 0.066))
        for x in range(-13, 15):
            edge = abs(x - offset)
            z = -13 + round(
                1.4 * math.sin(0.4 * x + 0.23 * y) + 0.72 * math.cos(0.64 * y)
            )
            if edge < 6:
                fill(x, y, min(z, -14), x, y, -12, "air")
            elif edge < 11 and math.cos(y * 0.29 + x * 0.12) > 0.32:
                end = z + round((edge - 3) * 1.3)
                material = "mossy_cobblestone" if y % 5 == 0 else "andesite"
                box((x, y, -13), (x, y, end), material)
        # Occasional native ledge trees and hanging greenery.
        if y in [79, 87, 109, 118, 145, 157]:
            sign = 1 if y in [87, 109, 157] else -1
            x = sign * (9 + y % 4)
            z = -6 + y % 3
            fill(min(x, sign * 12), y - 1, -14, max(x, sign * 12), y - 1, z, "stone")
            fill(x - 2, y, -11, x + 2, y, z + 2, "moss_block")
            fill(x, y + 1, z, x, y + 6, z, "spruce_log")
            for i in range(4):
                w = 2 - i // 2
                box(
                    (x - w, y + 4 + i, z - w),
                    (x + w, y + 4 + i, z + w),
                    "spruce_leaves",
                )

    # Low light on the seabed gives a depth cue on the way down the trench.
    for i in range(29):
        x = round(13 * math.sin(i * 2.4))
        z = round(94 + 14 * math.cos(i * 2.4))
        y = int(top[z - back, x - left])
        h = 2 + i % 8
        fill(x, y, z, x, y + h, z, "smooth_basalt")
        if i % 4 == 0:
            one(x, y + h + 1, z, "sea_lantern")
    # Start on a sheltered timber overlook facing the foot of the falls.
    fill(-12, 69, 5, -6, 81, 11, "air")
    fill(-12, 68, 5, -6, 68, 11, "spruce_planks")
    for x in (-12, -6):
        for z in (5, 11):
            fill(x, 58, z, x, 69, z, "stripped_spruce_log")
            one(x, 70, z, "lantern")
    fill(-14, 68, 7, -12, 68, 9, "spruce_planks")
    # A clear anchor in the terrain also makes it
    # possible for the mod to reject a mismatched or displaced world marker.
    fill(17, 196, -153, 19, 196, -152, "spruce_planks")
    fill(17, 197, -153, 19, 200, -152, "air")
    one(18, 195, -153, "chiseled_stone_bricks")
    one(18, 194, -153, "oxidized_copper")
    assert world[-153 - back, 195 + 64, 18 - left] == blocks["chiseled_stone_bricks"]
    assert world[18 - back, 69 + 64, -99 - left] == blocks["spruce_planks"]
    assert world[18 - back, 74 + 64, 103 - left] == blocks["water"]

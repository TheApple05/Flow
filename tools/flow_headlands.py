"""Compare a packaged headland build to its reference and natural neighbours."""

import argparse
import hashlib
import io
import json
import tempfile
import zlib
from pathlib import Path

import nbtlib as n
import numpy as np

from flow_basin import require
from flow_cove import load_climate, load_relief
from flow_cove_sites import SITE_VIEWS
from flow_cove_server import install
from flow_relief import NORTH, WEST, ground, name, sea_biomes, unpack
from flow_showcase import World, inspect, validate


def perimeter(world, survey):
    """Compare each boundary face against the corresponding stock column."""
    cx, cz = zip(*world.chunks)
    first, last = min(cx), max(cx)
    rear, front = min(cz), max(cz)
    outside, mismatch = [], []

    def compare(x, z, dx, dz):
        h = ground(world.chunk(x, z))
        u, v = (x - WEST) * 16, (z - NORTH) * 16
        if dz:
            v += 15 if dz > 0 else 0
            side = h[-1 if dz > 0 else 0, :]
            target = survey[v, u:u + 16]
            neighbour = survey[v + dz, u:u + 16]
        else:
            u += 15 if dx > 0 else 0
            side = h[:, -1 if dx > 0 else 0]
            target = survey[v:v + 16, u]
            neighbour = survey[v:v + 16, u + dx]
        mismatch.extend(abs(side - target))
        outside.extend(abs(side - neighbour))

    for x in range(first, last + 1):
        compare(x, rear, 0, -1)
        compare(x, front, 0, 1)
    for z in range(rear, front + 1):
        compare(first, z, -1, 0)
        compare(last, z, 1, 0)
    changes = np.asarray(outside)
    return dict(
        chunks=len(world.chunks), faces=len(outside),
        worst_jump=int(changes.max()), steep_jumps=int((changes > 4).sum()),
        mean_jump=round(float(changes.mean()), 4),
        changed_from_natural=int(np.count_nonzero(mismatch)),
    )


def compare(reference, candidate, relief):
    natural = load_relief(relief)
    with tempfile.TemporaryDirectory(prefix="flow-compare-") as tmp:
        a, b = Path(tmp) / "reference", Path(tmp) / "candidate"
        old_sha, new_sha = install(reference, a), install(candidate, b)
        old, new = World(a), World(b)
        require(len(old.chunks) == 440 and len(new.chunks) == 960, "wrong version pair")
        protected = hashlib.sha256()
        count = 0
        for z in range(-12, 6):
            for x in range(-8, 8):
                before = zlib.decompress(old.chunks[x, z])
                require(before == zlib.decompress(new.chunks[x, z]), f"core changed at {x}, {z}")
                protected.update(before)
                count += 1
        views = inspect(new)
        validate(views)
        legacy, revised = perimeter(old, natural), perimeter(new, natural)
        require(revised["changed_from_natural"] == 0, "changed ground at the join")
        require(revised["steep_jumps"] < legacy["steep_jumps"], "no terrain improvement")
        return dict(
            reference=old_sha, candidate=new_sha, before=legacy, after=revised,
            protected_chunks=count, core_sha256=protected.hexdigest(), survey=views,
        )


def wet_at_sea(chunk):
    """The upper water block has Y 62. Its top surface reaches the Y 63 datum."""
    section = next(s for s in chunk["sections"] if int(s["Y"]) == 3)
    field = section["block_states"]
    palette = np.array([name(s) in {"water", "seagrass"} for s in field["palette"]])
    if len(palette) == 1:
        return np.full((16, 16), palette[0])
    ids = unpack(field["data"], 4096, max(4, (len(palette) - 1).bit_length()))
    return palette[ids.reshape(16, 16, 16)[14]]


def straight_edges(grid, wet):
    """Uninterrupted axis-aligned biome changes between adjoining water blocks."""
    runs = []
    for climate, sea in ((grid, wet), (grid.T, wet.T)):
        changed = sea[1:] & sea[:-1] & (climate[1:] != climate[:-1])
        for row in changed:
            ends = np.flatnonzero(np.diff(np.pad(row.astype(int), 1)))
            runs.extend((ends[1::2] - ends[::2]).tolist())
    return dict(longest=max(runs, default=0), over_32=sum(r > 32 for r in runs),
                boundaries=sum(runs))


def without_climate(tag):
    """Quantify the only allowed difference without changing the cached block data."""
    tag = tag.copy()
    sections = n.List[n.Compound]()
    for source in tag["sections"]:
        sections.append(n.Compound({k: v for k, v in source.items() if k != "biomes"}))
    tag["sections"] = sections
    data = io.BytesIO()
    n.File(tag).write(data)
    return data.getvalue()


def compare_climate(reference, candidate, relief, climate):
    load_relief(relief)
    stock = load_climate(climate, relief)[16:-16, 16:-16]
    before = np.empty_like(stock)
    after = np.empty_like(stock)
    water = np.zeros(stock.shape, dtype=bool)
    with tempfile.TemporaryDirectory(prefix="flow-climate-") as tmp:
        a, b = Path(tmp) / "before", Path(tmp) / "after"
        old_sha, new_sha = install(reference, a), install(candidate, b)
        old, new = World(a), World(b)
        require(old.chunks.keys() == new.chunks.keys() and len(new.chunks) == 960, "footprint changed")
        digest = hashlib.sha256()
        for x, z in sorted(old.chunks):
            original, updated = old.chunk(x, z), new.chunk(x, z)
            body = without_climate(original)
            require(body == without_climate(updated), f"changed more than climate in {x} {z}")
            digest.update(body)
            u, v = (x - WEST - 1) * 16, (z - NORTH - 1) * 16
            at = np.s_[v:v+16, u:u+16]
            before[at], after[at] = sea_biomes(original), sea_biomes(updated)
            water[at] = wet_at_sea(updated)
        views = inspect(new)
        validate(views)

    rim = np.ones(stock.shape, dtype=bool)
    rim[4:-4, 4:-4] = False
    require(np.array_equal(after[rim], stock[rim]), "sea climate differs at outer join")
    legacy, revised = straight_edges(before, water), straight_edges(after, water)
    require(revised["longest"] < legacy["longest"], "straight water boundary did not shrink")
    sites = {site: after[z - (NORTH+1)*16, x - (WEST+1)*16]
             for site, ((x, _, z), _) in SITE_VIEWS.items()}
    require(sites["abyss"] == "minecraft:deep_ocean", "lost the deep ocean")
    require(sites["lagoon"] == "minecraft:warm_ocean", "lost the warm lagoon")
    return dict(
        reference=old_sha, candidate=new_sha, chunks=len(new.chunks),
        non_biome_sha256=digest.hexdigest(), checked_perimeter=int(rim.sum()),
        water_columns=int(water.sum()), before=legacy, after=revised,
        sites=sites, survey=views,
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for option in ("reference", "candidate", "relief", "output"):
        parser.add_argument("--" + option, required=True, type=Path)
    parser.add_argument("--climate", type=Path, help="compare two extended maps, changing only biomes")
    args = parser.parse_args()
    if args.climate:
        report = compare_climate(args.reference, args.candidate, args.relief, args.climate)
    else:
        report = compare(args.reference, args.candidate, args.relief)
    with args.output.open("x", encoding="utf8") as f:
        f.write(json.dumps(report, indent=2) + "\n")
    print(report["before"], report["after"])

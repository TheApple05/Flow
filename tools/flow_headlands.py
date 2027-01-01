"""Compare a packaged headland build to its reference and natural neighbours."""

import argparse
import hashlib
import json
import tempfile
import zlib
from pathlib import Path

import numpy as np

from flow_basin import require
from flow_cove import load_relief
from flow_cove_server import install
from flow_relief import NORTH, WEST, ground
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


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("reference", "candidate", "relief", "output"):
        parser.add_argument("--" + name, required=True, type=Path)
    args = parser.parse_args()
    report = compare(args.reference, args.candidate, args.relief)
    with args.output.open("x", encoding="utf8") as f:
        f.write(json.dumps(report, indent=2) + "\n")
    print(report["before"], report["after"])

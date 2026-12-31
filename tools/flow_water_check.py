"""Reconstruct the water budget from a saved Cascade Cove independent of the mod."""

import argparse
import hashlib
import json
import struct
from pathlib import Path

from flow_basin import require


def read(data):
    offset = 0

    def take(layout):
        nonlocal offset
        row = struct.unpack_from("<" + layout, data, offset)
        offset += struct.calcsize("<" + layout)
        return row

    def count(limit):
        (n,) = take("H")
        require(n <= limit, "count out of range")
        return range(n)

    magic, *origin = take("4s3i")
    require(magic == b"FCS\x01", "unrecognized shore save")
    enabled, effects, step, ocean, waves, _rain, _evap, fall = take("BHQB3fB")
    mouth = take("3i") if fall else None
    impact = take("3f")
    (
        start,
        feed,
        incoming,
        outgoing,
        rain_in,
        evap_out,
        edits,
        launches,
        joined,
        impacts,
    ) = take("7q3Q")
    columns = [take("iii5fi") for _ in range(32 * 40)]
    parcels = [take("6fiiHB") for _ in count(1024)]
    held = [take("Hii") for _ in count(1280)]
    (_cursor,) = take("H")
    dirty = [take("H")[0] for _ in count(1280)]
    require(offset == len(data), "trailing bytes")
    balance = start + feed + incoming - outgoing + rain_in - evap_out + edits
    ground = sum(row[1] for row in columns)
    air = sum(row[6] for row in parcels)
    retained = sum(row[1] for row in held)
    for volume, fresh in [row[1:3] for row in columns + held] + [
        row[6:8] for row in parcels
    ]:
        require(0 <= fresh <= volume, "composition error")
    require(ground + air + retained == balance, "unbalanced saved volume")
    return {
        "sha256": hashlib.sha256(data).hexdigest(),
        "step": step,
        "stored": balance,
        "start": start,
        "feed": feed,
        "in": incoming,
        "out": outgoing,
        "rain": rain_in,
        "evap": evap_out,
        "edits": edits,
        "ground": ground,
        "airborne": air,
        "held": retained,
        "air": len(parcels),
        "dirty": len(dirty),
        "origin": origin,
        "mouth": mouth,
        "impacts": impacts,
        "joined": joined,
        "splashes": launches,
        "ocean": bool(ocean),
        "enabled": bool(enabled),
        "waves": round(waves, 3),
        "effects": effects,
        "impact": [round(v, 3) for v in impact],
    }


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("save", type=Path, help="shore.bin from a stopped world")
    p.add_argument(
        "--sealed-against",
        type=Path,
        help="earlier save with all water inputs and outputs closed",
    )
    args = p.parse_args()
    result = read(args.save.read_bytes())
    if args.sealed_against:
        previous = read(args.sealed_against.read_bytes())
        require(result["step"] > previous["step"], "water did not advance")
        for key in (
            "origin",
            "stored",
            "start",
            "feed",
            "in",
            "out",
            "rain",
            "evap",
            "edits",
        ):
            require(result[key] == previous[key], f"changed {key} in sealed restart")
        result["sealed_restart"] = previous["sha256"]
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()

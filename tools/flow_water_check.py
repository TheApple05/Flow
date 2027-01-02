"""Reconstruct the water budget from a saved Cascade Cove independent of the mod."""

import argparse
import hashlib
import json
import math
import struct
from pathlib import Path

from flow_basin import require


def read(data, *, shelf=None, footprint=None):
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

    remote, mapped = 0, 0
    surveyed = 0
    plants = ()
    if data.startswith(b"FCS\x09"):
        _, surveyed = take("4sH")
        require(surveyed <= 1280, "bad plant survey position")
        plants = take("1280B")
    if data[offset:offset + 4] == b"FCS\x07":
        _, remote, mapped = take("4sQB")
        require(mapped in (0, 1) and (mapped or remote), "bad map state")
        if mapped:
            take(f"{(180 - 10 + 1) * 40 * 4}s")
    crests = data[offset:offset + 4] == b"FCS\x08"
    if crests:
        take("4s")
    magic, *origin = take("4s3i")
    require(magic[:3] == b"FCS" and 1 <= magic[3] <= 6, "unrecognized shore save")
    enabled, effects, step, ocean, waves, _rain, _evap, fall = take("BHQB3fB")
    require(not (mapped or remote) or magic[3] >= 4, "bad map version")
    require(remote <= step, "more remote ticks than total steps")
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
    if plants:
        require(magic[3] >= 4, "bad vegetation version")
        require(
            all(-8 <= row[0] <= 10 - n for row, n in zip(columns, plants, strict=True)),
            "plant height above shore limit",
        )
    parcels = [take("6fiiHB") for _ in count(1024)]
    strips = [r for r in parcels if 8 <= r[-1] <= 11]
    require(bool(strips) == crests and len(strips) <= 128, "bad crest header")
    require(all(1 <= r[-2] <= 15 for r in strips), "bad crest lifetime")
    require(all(r[-1] == 255 or r[-1] < 5 or 8 <= r[-1] <= 11 for r in parcels), "bad lane")
    held = [take("Hii") for _ in count(1280)]
    (_cursor,) = take("H")
    dirty = [take("H")[0] for _ in count(1280)]
    films = [take("8B7H") for _ in columns] if magic != b"FCS\x01" else []
    chemistry = {}
    if magic[3] >= 3:
        samples = [take("9f") for _ in range(len(columns) + len(parcels) + len(held))]
        for i, row in enumerate(samples):
            require(
                -5 <= row[0] <= 100 and all(0 <= v <= 1 for v in row[1:8]),
                "invalid tracer",
            )
            require(
                0 <= row[8] <= (1e8 if i < len(columns) else 1),
                "invalid bed store or mud",
            )
        wet = [(c[1], s) for c, s in zip(columns, samples) if c[1] > 0]
        chemistry["deposit"] = sum(s[8] for s in samples[: len(columns)])
        if wet:
            for i, name in enumerate(
                (
                    "celsius",
                    "minerals",
                    "dissolved",
                    "organic",
                    "pollution",
                    "stagnation",
                    "algae",
                    "silt",
                )
            ):
                chemistry[name] = sum(n * s[i] for n, s in wet) / sum(n for n, _ in wet)
    controls = {}
    if magic[3] >= 4:
        names = "discharge gravity viscosity tension windx windz tidecm wavecm weather impact frequency intensity kind center radius percent duration left"
        controls = dict(zip(names.split(), take("18h"), strict=True))
        require(1 <= controls["discharge"] <= 4096, "waterfall rate")
        require(0 <= controls["left"] <= controls["duration"] <= 1200, "pulse timer")
    ledges = []
    if magic[3] >= 5:
        ledges = [take("3Bii12f") for _ in count(512)]
        require(
            (magic[3] == 6 or len(ledges) > 0) and len(ledges) + len(parcels) <= 1024,
            "water sample limit",
        )
        require(len({r[:3] for r in ledges}) == len(ledges), "duplicate ledge")
        for x, y, z, mass, fresh, u, v, foam, celsius, *values in ledges:
            require(x < 32 and 11 <= y <= 180 and z < 40, "ledge outside patch")
            require(0 < mass <= 4096 and 0 <= fresh <= mass, "ledge volume")
            require(
                max(abs(u), abs(v)) <= 5
                and 0 <= foam <= 1
                and -5 <= celsius <= 100
                and all(0 <= v <= 1 for v in values),
                "ledge sample",
            )
    fleet = set()
    rowing = []
    aboard = 0
    if magic[3] == 6:
        (modes,) = take("B")
        require(modes <= 15, "hull switches")
        for _ in count(24):
            key, cell, amount, fresh, temp, *blend = take("16sHii9f")
            require(key not in fleet and cell < 1280, "invalid berth or duplicate hull")
            fleet.add(key)
            require(
                0 <= fresh <= amount <= 3072
                and -5 <= temp <= 100
                and all(0 <= x <= 1 for x in blend),
                "boat water",
            )
            pitch, roll, dp, dr, yaw, stroke, speed, cargo, riders, down, righting = (
                take("8f3B")
            )
            require(
                abs(pitch) <= 0.9
                and abs(roll) <= math.pi + 1e-6
                and abs(dp) <= 3
                and abs(dr) <= 5
                and abs(yaw) <= 0.48
                and 0 <= stroke <= math.tau + 1e-6
                and 0 <= speed <= 1
                and 0 <= cargo <= 1
                and riders <= 4
                and down + righting <= 1
                and (not down or modes & 2),
                "invalid hull state",
            )
            rowing.append(dict(cell=cell, riders=riders, angle=stroke))
            aboard += amount
        require(fleet or modes != 1, "unnecessary fleet extension")
    stores = {
        key: sum(row[idx] for row in films)
        for idx, key in enumerate(
            ("soil", "groundwater", "snow", "slush", "ice", "vapor", "pendant"), start=8
        )
    }
    stores["beads"] = sum(sum(row[4:8]) for row in films)
    for row in films:
        require(row[0] <= 5 and max(row[2:4]) <= 1, "invalid material or climate")
        require(
            all(
                n <= cap
                for n, cap in zip(row[8:], (96, 4096, 4096, 256, 1024, 256, 256))
            ),
            "invalid phase capacity",
        )
    require(offset == len(data), "trailing bytes")
    balance = start + feed + incoming - outgoing + rain_in - evap_out + edits
    ground = sum(row[1] for row in columns)
    air = sum(row[6] for row in parcels)
    retained = sum(row[1] for row in held)
    for volume, fresh in [row[1:3] for row in columns + held] + [
        row[6:8] for row in parcels
    ]:
        require(0 <= fresh <= volume, "composition error")
    perched = sum(r[3] for r in ledges)
    require(
        ground + air + perched + retained + aboard + sum(stores.values()) == balance,
        "unbalanced saved volume",
    )
    result = {
        "sha256": hashlib.sha256(data).hexdigest(),
        "step": step,
        "remote_steps": remote,
        "mapped": bool(mapped),
        "stored": balance,
        "start": start,
        "feed": feed,
        "in": incoming,
        "out": outgoing,
        "rain": rain_in,
        "evap": evap_out,
        "edits": edits,
        "ground": ground,
        "contact": stores,
        "plants": sum(plants),
        "surveyed": surveyed,
        "chemistry": chemistry,
        "physics": controls,
        "airborne": air,
        "perched": perched,
        "shelves": len(ledges),
        "held": retained,
        "boats": len(fleet),
        "rowing": rowing,
        "aboard": aboard,
        "air": len(parcels),
        "breaking": len(strips),
        "breaking_units": sum(r[6] for r in strips),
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
    if footprint is not None:
        # A collision block is not another store. Display the liquid-only
        # level beside the last projection, without adding either to storage.
        x0, z0, x1, z1 = footprint
        x, y, z = origin
        require(x <= x0 <= x1 < x + 32 and z <= z0 <= z1 < z + 40,
                "footprint outside the managed shore")
        sample = result["footprint"] = []
        for k in range(z0, z1 + 1):
            for i in range(x0, x1 + 1):
                bed, mass, fresh, foam, _, _, _, _, last = columns[(k - z) * 32 + i - x]
                sample.append({
                    "x": i, "z": k, "bed_y": y + bed, "units": mass, "fresh": fresh,
                    "foam": round(foam, 5), "liquid_y": y + bed + mass / 4096,
                    "projected_eighths": last - 8 * bed,
                })
    if shelf is not None:
        inside = [
            row
            for row in ledges
            if all(shelf[i] <= origin[i] + row[i] <= shelf[i + 3] for i in range(3))
        ]
        result["selected"] = {
            "cells": len(inside),
            "units": sum(row[3] for row in inside),
            "fresh": sum(row[4] for row in inside),
        }
    return result


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("save", type=Path, help="shore.bin from a stopped world")
    p.add_argument(
        "--sealed-against",
        type=Path,
        help="earlier save with all water inputs and outputs closed",
    )
    p.add_argument(
        "--footprint", type=int, nargs=4, metavar=("X0", "Z0", "X1", "Z1"),
        help="inspect each saved liquid column and collision projection in the inclusive box",
    )
    args = p.parse_args()
    result = read(args.save.read_bytes(), footprint=args.footprint)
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

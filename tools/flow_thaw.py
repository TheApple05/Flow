"""Freeze a pool, replace one ice block and revisit in warmer weather.

Run once on a disposable creative Overworld, quit, then run with --resume
on the same world. Changes blocks and biomes around (0,146,0).
"""

import argparse
import json
from pathlib import Path

from flow_basin import Client, require, volume
from flow_seasons import start


POOL = (-1, 146, -1, 1, 146, 1)
BUILT = (0, 146, 0)


def observe(c, result, name):
    state = c.status()
    blocks = c.blocks(POOL)
    frozen = sorted(p for p, block in blocks.items() if block == "ice")
    water = sum(volume(blocks).values())
    result[name] = dict(counters=state, ice=frozen, water=water)
    require(state["units"] == water and water + 8 * len(frozen) == 72, "unbalanced pool")
    require(BUILT in frozen and state["ice"] < 8 * len(frozen), "player ice adopted")
    require(not state["supplied"] and not state["returned"], "unexpected exchange")
    return state, frozen


def run(c, result, resume):
    if not resume:
        start(c)
        for command in (
            "fill -2 145 -2 2 146 2 stone",
            "fill -1 146 -1 1 149 1 air",
            "fillbiome -9 136 -9 9 155 9 plains",
            "setblock 0 146 0 ice",
            "flow region -1 146 -1 1 147 1",
            "flow effect freeze true",
            "fill -1 146 -1 1 146 1 water replace air",
        ):
            c.command(command)
        c.call("wait", 45)
        before, _ = observe(c, result, "warm")
        require(before["units"] == 64 and before["ice"] == 0, "incorrect starting ownership")
        c.command("fillbiome -9 136 -9 9 155 9 snowy_plains")
        c.call("wait", 96)
        c.command("flow effect freeze false")
        c.call("wait", 25)
        cold, occupied = observe(c, result, "cold")
        require(cold["ice"] >= 16 and cold["units"] + cold["ice"] == 64,
                "expected at least two tracked cubes")
        x, y, z = next(p for p in occupied if p != BUILT)
        c.command(f"setblock {x} {y} {z} stone")
        c.command(f"setblock {x} {y} {z} ice")
        c.call("wait", 25)
        held, _ = observe(c, result, "replaced")
        require(held["ice"] == cold["ice"] - 8, "replaced block still eligible for thaw")
    else:
        c.call("wait-for", "loaded", "--timeout", 60)
        c.call("wait", 25)
        before, _ = observe(c, result, "reopened")
        require(before["ice"] > 0 and before["ice"] + before["units"] == 56,
                "did not restore ownership")
        c.command("fillbiome -9 136 -9 9 155 9 plains")
        c.call("wait", 46)
        held, _ = observe(c, result, "disabled")
        require(held["ice"] == before["ice"] and not held["thawed"], "disabled thaw")
        c.command("flow effect freeze true")
        c.call("wait", 20 * (before["ice"] // 8 + 2))
        warm, remaining = observe(c, result, "thawed")
        require(not warm["ice"] and warm["thawed"] == before["ice"], "lost meltwater")
        require(warm["units"] == 56 and len(remaining) == 2, "manual ice changed")
        c.call("wait", 42)
        later, _ = observe(c, result, "settled")
        require(later["thawed"] == warm["thawed"], "double thaw")
    result["ok"] = True


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--ctl", required=True)
    p.add_argument("--socket", required=True)
    p.add_argument("--out", required=True, type=Path)
    p.add_argument("--disposable", action="store_true", required=True)
    p.add_argument("--resume", action="store_true")
    args = p.parse_args()
    result = {}
    with args.out.open("x", encoding="utf8") as out:
        try:
            run(Client(args.ctl, args.socket), result, args.resume)
        finally:
            print(json.dumps(result, indent=2), file=out)


if __name__ == "__main__":
    main()

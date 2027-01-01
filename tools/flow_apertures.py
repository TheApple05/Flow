"""Check real server collision geometry in an isolated creative Overworld.
Replaces (-3,245,-2)..(3,251,2). Requires operator permission.
"""

import argparse
import json
from pathlib import Path

from flow_basin import Client, require, volume

HORIZONTAL = (-1, 248, 0, 1, 248, 0)
VERTICAL = (0, 247, 0, 0, 249, 0)
CENTER = (0, 248, 0)


def run(c, report):
    require(
        c.call("state")["gamemode"] in ("creative", "spectator"), "need a test world"
    )
    c.command("gamemode spectator @s")
    c.command("tp @s 0 251 5")
    c.call("wait", 8)
    c.call("wait-for", "loaded", "--timeout", 45)
    require(c.call("state")["player"]["block_pos"] == [0, 251, 5], "not at tank")
    c.command("weather clear")
    c.command("flow auto false")
    c.command("fill -3 245 -2 3 251 2 stone")
    # Side voids keep a fence freestanding. The region has only two wettable cells.
    c.command("fill 0 248 -1 0 248 1 air")
    for box, cases in (
        (
            HORIZONTAL,
            [
                ("solid", "stone", 8, 0),
                ("slab_below_lip", "stone_slab[type=bottom]", 4, 0),
                ("slab_above_lip", "stone_slab[type=bottom]", 8, 4),
                ("wet_slab", "stone_slab[type=bottom,waterlogged=true]", 8, 4),
                ("fence", "oak_fence", 8, 4),
                ("stairs_up", "stone_stairs[facing=east]", 8, 0),
                ("stairs_across", "stone_stairs[facing=north]", 8, 4),
                ("plate_across", "oak_trapdoor[open=true,facing=east]", 8, 0),
                ("plate_along", "oak_trapdoor[open=true,facing=north]", 8, 4),
            ],
        ),
        (
            VERTICAL,
            [
                ("trap_shut", "oak_trapdoor[open=false]", 8, 0),
                ("trap_open", "oak_trapdoor[open=true]", 8, 8),
            ],
        ),
    ):
        cells = " ".join(map(str, box))
        donor, outlet = (box[:3], box[3:]) if box == HORIZONTAL else (box[3:], box[:3])
        c.command("flow region " + cells)
        for name, block, amount, expected in cases:
            c.command("fill " + cells + " air")
            c.command("setblock 0 248 0 " + block)
            c.call("wait", 8)
            initial = c.blocks(box)
            barrier = initial[CENTER]
            require(
                barrier.split("[")[0] == block.split("[")[0], f"{name} shape missing"
            )
            require(c.status()["units"] == 0, f"{name} fluid injected by barrier")
            c.command(f"setblock {' '.join(map(str, donor))} water[level={8 - amount}]")
            c.call("wait", 32)
            states = c.blocks(box)
            n = volume(states)
            count = c.status()
            report[name] = {
                "shape": barrier,
                "input": amount,
                "donor": n.get(donor, 0),
                "outlet": n.get(outlet, 0),
                "server": count["units"],
            }
            require(states[CENTER] == barrier, f"{name} shape changed")
            require(
                sum(n.values()) == count["units"] == amount, f"{name} storage mismatch"
            )
            require(
                n.get(outlet, 0) == expected, f"{name} passage mismatch {report[name]}"
            )
        c.command("fill " + cells + " air")
        c.call("wait", 8)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ctl", required=True)
    parser.add_argument("--socket", required=True)
    parser.add_argument("--disposable", action="store_true", required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    result = {}
    try:
        run(Client(args.ctl, args.socket), result)
    finally:
        args.output.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    print(f"Passed {len(result)} live shape tests")

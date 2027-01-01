"""Revisit a shallow pool with a divided floor, colored banks and open sky.

This uses only ordinary blocks and client settings. Use a disposable
creative world. Positions (3,198,3)..(13,205,13) are overwritten.
"""
import argparse
import json
from pathlib import Path

from flow_basin import Client, require, volume
from flow_take import settings
from flow_terrain import position, terrain


def run(c, report, folder, baseline):
    require(c.call("state")["gamemode"] == "creative", "requires a fresh creative world")
    c.command("gamemode spectator @s")
    c.command("weather clear 800")
    c.command("time set noon")
    c.call("key", "f1", "tap")
    position(c, 0)
    for command in (
        "flowstyle smooth", "flowstyle quality high", "flowstyle drift 0",
        "flowstyle effect ripples false",
        "fill 3 198 3 13 199 13 sandstone",
        "fill 4 198 4 7 198 12 black_concrete",
        "fill 4 199 4 12 205 12 air",
        "fill 4 199 4 12 199 12 water",
        "fill 3 200 3 5 204 3 orange_concrete",
        "fill 6 200 3 8 202 3 white_concrete",
        "fill 9 200 3 12 203 3 spruce_planks",
        "fill 11 204 3 12 205 3 oak_leaves[persistent=true]",
    ):
        c.command(command)
    c.call("wait", 60)

    def capture(name, style="smooth", quality="high", look=None, eye=None):
        if eye is not None:
            c.command("tp @s " + " ".join(map(str, eye)))
            c.call("wait", 9)
        if look is not None:
            c.call("look-at", *look)
        c.command("time set noon")
        c.call("wait", 24)
        mode = settings(c)
        counts = terrain(c)
        wet = volume(c.blocks((4, 199, 4, 12, 199, 12)))
        report[name] = dict(view=mode, units=sum(wet.values()), **counts)
        c.call("screenshot", folder / (name + ".png"))
        require((mode[0], mode[1]) == (style, quality), name + " settings")
        require(len(wet) == 81 and min(wet.values()) == 8, name + " changed the pool")
        if not baseline:
            rich = counts["inland"] > 0
            cheap = counts["simple"] > 0
            require(rich == (style != "off" and quality == "high"), name + " detail path")
            require(cheap == (style != "off" and quality == "potato"), name + " fallback")

    capture("approach")
    capture("above", eye=(8.5, 207, 8.5), look=(8.5, 199.6, 8.4))
    capture("edge", eye=(8.5, 198.96, 12.5), look=(8.5, 199.8, 7.5))
    c.command("flowstyle realistic")
    capture("realistic", "realistic")
    c.command("flowstyle voxel")
    capture("voxel", "voxel")
    c.command("flowstyle smooth")
    c.command("flowstyle effect ripples true")
    c.command("flowstyle quality potato")
    capture("potato", quality="potato")
    c.command("flowstyle off")
    capture("original", "off", "potato")
    c.command("flowstyle smooth")
    c.command("flowstyle quality high")
    capture("return")
    report["ok"] = True


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--ctl", required=True)
    p.add_argument("--socket", required=True)
    p.add_argument("--disposable", action="store_true", required=True)
    p.add_argument("--baseline", action="store_true", help="older build without submission counters")
    p.add_argument("--out", type=Path, required=True)
    args = p.parse_args()
    report = dict(baseline=args.baseline, ok=False)
    with args.out.open("x", encoding="utf-8") as out:
        try:
            run(Client(args.ctl, args.socket), report, args.out.parent, args.baseline)
        finally:
            json.dump(report, out, indent=2)


if __name__ == "__main__":
    main()

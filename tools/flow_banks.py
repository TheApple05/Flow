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


def reflection(folder):
    """Measure a response to the wall, below it in the water, with a repeat control."""
    from PIL import Image

    samples = []
    for name in ("red", "blue", "red_again"):
        with Image.open(folder / (name + ".png")) as frame:
            w, h = frame.size
            require(abs(w / h - 16 / 9) < 0.01, "fixed camera requires 16:9")
            # The central portion is reflected water, below the wall's foot.
            area = frame.convert("RGB").crop((int(0.42*w), int(0.475*h), int(0.58*w), int(0.75*h)))
            samples.append([r-b for r, _, b in area.getdata()])
            width = area.width
    a, b, c = samples
    response = [min(x, z) - y for x, y, z in zip(a, b, c)]
    drift = [abs(x-z) for x, z in zip(a, c)]
    good = [r > d + 2 for r, d in zip(response, drift)]
    coverage = [sum(good[k:k+width])/width for k in range(0, len(good), width)]
    return {
        "pixels": len(a), "rows": len(coverage),
        "responsive": sum(good), "missed_rows": sum(v == 0 for v in coverage),
        "mean_red_minus_blue_change": round(sum(response)/len(a), 4),
        "mean_repeat_difference": round(sum(drift)/len(a), 4),
    }


def run(c, report, folder, baseline, compare=False):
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
    if compare:
        c.command("flowstyle realistic")
        c.command("flowstyle effect ripples false")
        for name, wall in (("red", "red"), ("blue", "blue"), ("red_again", "red")):
            c.command(f"fill 3 200 3 13 205 3 {wall}_concrete")
            capture(name, "realistic")
        report["reflection"] = reflection(folder)
        c.command("flowstyle smooth")
        c.command("flowstyle effect ripples true")
    report["ok"] = True


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--ctl", required=True)
    p.add_argument("--socket", required=True)
    p.add_argument("--disposable", action="store_true", required=True)
    p.add_argument("--baseline", action="store_true", help="older build without submission counters")
    p.add_argument("--mirror", action="store_true", help="switch the far wall red, blue, then red")
    p.add_argument("--out", type=Path, required=True)
    args = p.parse_args()
    report = dict(baseline=args.baseline, ok=False)
    with args.out.open("x", encoding="utf-8") as out:
        try:
            run(Client(args.ctl, args.socket), report, args.out.parent, args.baseline, args.mirror)
        finally:
            json.dump(report, out, indent=2)


if __name__ == "__main__":
    main()

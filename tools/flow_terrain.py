"""Check dry-section skipping, placement and return on a fresh creative world.

Overwrites (3,198,3) through (13,202,13), changes weather and travels to
x=512. Only use a disposable world. Review the saved frames as well as the
counters. Requires Pillow, a 16:9 client, default FOV and the default pack.
The near and far readings compare the same view over two floor materials.
"""

import argparse
import json
import re
from pathlib import Path

from flow_basin import Client, require, volume
from flow_take import settings


def terrain(c):
    marker = c.call("events", "--limit", 1)["last"]
    c.command("flowstyle terrain")
    c.call("wait-for", "chat", "Flow terrain", "--since", marker, "--timeout", 8)
    for e in c.call("events", "--since", marker)["events"]:
        if e["event"] == "chat" and "Flow terrain" in e["text"]:
            counts = {k: int(v) for k, v in re.findall(r"(\w+)=(\d+)", e["text"])}
            require(counts.keys() >= {"columns", "dry", "candidates", "unknown", "reopened"},
                    "incomplete terrain diagnostics")
            return counts
    raise AssertionError("missing terrain diagnostics")


def position(c, x):
    c.command(f"tp @s {x + 8.5} 203.25 16.5")
    c.call("wait", 8)
    c.call("wait-for", "loaded", "--timeout", 60)
    c.call("look-at", x + 8.5, 199.5, 8.5)
    c.call("wait", 45)


def bed_contrast(directory):
    """Compare only pixels over the water in the fixed 16:9 test view."""
    from PIL import Image, ImageStat

    readings = {}
    for name in ("returned", "slate", "sand"):
        with Image.open(directory / (name + ".png")) as frame:
            w, h = frame.size
            require(abs(w / h - 16 / 9) < 0.01, "use 16:9 to measure floor contrast")
            # The back of the tank lies outside the eight-block detail pass.
            # The front lies inside it. Stay clear of the walls and horizon.
            samples = {}
            for zone, y0, y1 in (("far", 0.396, 0.46), ("near", 0.637, 0.68)):
                box = (round(w * .43), round(h * y0), round(w * .57), round(h * y1))
                samples[zone] = round(ImageStat.Stat(frame.crop(box).convert("L")).mean[0], 2)
            readings[name] = samples
    for where in ("near", "far"):
        light = min(readings[k][where] for k in ("returned", "sand"))
        readings[where + "_delta"] = round(light - readings["slate"][where], 2)
    return readings


def run(c, report, directory):
    require(c.call("state")["gamemode"] == "creative", "requires a fresh creative world")
    c.command("gamemode spectator @s")
    c.command("time set noon")
    c.command("weather clear 900")
    c.command("flowstyle smooth")
    c.call("key", "f1", "tap")
    position(c, 0)
    c.command("fill 3 198 3 13 199 13 sandstone")
    c.command("fill 4 199 4 12 202 12 air")
    c.call("wait", 38)
    report["empty"] = terrain(c)
    c.call("screenshot", directory / "empty.png")

    def inspect(name):
        row = report[name] = terrain(c)
        row["style"] = settings(c)[0]
        row["units"] = sum(volume(c.blocks((4, 199, 4, 12, 199, 12))).values())
        c.call("screenshot", directory / (name + ".png"))

    # A single placement dirties a section before the rest of the level fills.
    c.command("setblock 8 199 8 water")
    c.call("wait", 18)
    inspect("placed")
    c.command("fill 4 199 4 12 199 12 water")
    c.call("wait", 48)
    inspect("filled")
    c.command("flowstyle off")
    c.call("wait", 42)
    inspect("stock_view")
    c.command("flowstyle smooth")
    c.call("wait", 42)
    inspect("restored")
    position(c, 512)
    report["away"] = terrain(c)
    position(c, 0)
    inspect("returned")
    for name, block in (("slate", "black_concrete"), ("sand", "sandstone")):
        c.command("fill 4 198 4 12 198 12 " + block)
        c.call("wait", 42)
        inspect(name)
    report["bed"] = bed_contrast(directory)

    first, final = report["empty"], report["returned"]
    checks = report["checks"] = {
        "single": report["placed"]["units"] > 0,
        "full": all(report[k]["units"] == 81 * 8 for k in
                    ("filled", "stock_view", "restored", "returned", "slate", "sand")),
        "styles": [report[k]["style"] for k in ("filled", "stock_view", "restored", "returned")]
                  == ["smooth", "off", "smooth", "smooth"],
        "indexed": first["columns"] > 0,
        "skip": first["dry"] > 0,
        "sprite": final.get("atlas") == 1,
        "front_bed": report["bed"]["near_delta"] > 15,
        "back_bed": report["bed"]["far_delta"] > 15,
        "reopen": report["placed"]["reopened"] > first["reopened"],
        "render": report["filled"]["candidates"] > first["candidates"],
        "return": final["candidates"] > report["away"]["candidates"],
    }
    report["ok"] = all(checks.values())
    require(report["ok"], f"terrain checks {checks}")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--ctl", required=True)
    p.add_argument("--socket", required=True)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--disposable", action="store_true", required=True)
    args = p.parse_args()
    report = {}
    frames = args.out.parent / (args.out.stem + "-frames")
    frames.mkdir()
    try:
        run(Client(args.ctl, args.socket), report, frames)
    finally:
        with args.out.open("x", encoding="utf8") as f:
            json.dump(report, f, indent=2)
            f.write("\n")


if __name__ == "__main__":
    main()

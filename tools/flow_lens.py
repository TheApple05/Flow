"""Check the camera on a real rise, a local exit and a long teleport.

Requires a fresh creative profile on an isolated client. Replaces the area
(-10,171,-9)..(10,179,9), changes the weather and switches to spectator.
Review the saved frames alongside the counters. The volume must be unchanged.
"""

import argparse
import json
from pathlib import Path

from flow_basin import Client, require, volume
from flow_terrain import terrain
from flow_waders import key


def run(c, report, directory):
    require(c.call("state")["gamemode"] == "creative", "requires a fresh creative world")
    for command in (
        "gamemode spectator @s", "time set noon", "weather clear 900",
        "tp @s 0.5 184 3.5", "flowstyle smooth", "flowstyle quality high",
        "fill -10 171 -9 10 179 9 stone", "fill -8 177 -8 8 179 8 water",
    ):
        c.command(command)
    c.call("key", "f1", "tap")
    c.call("wait", 40)
    c.call("look-at", 0.5, 181, -8.5)

    def inspect(name):
        c.call("screenshot", directory / (name + ".png"))
        report[name] = terrain(c)
        player = c.call("state")["player"]
        report[name]["player"] = {k: player.get(k) for k in ("block_pos", "position", "pitch")}

    def dip():
        c.command("tp @s 0.5 177.5 3.5")
        c.call("wait", 16)

    def rise():
        c.command("tp @s 0.5 179.3 3.5")
        c.call("wait", 4)

    dip()
    rise()
    inspect("default")
    # Select the eye height directly. A player teleport gives us feet
    # and the client can still be converging on the player's pose.
    c.command("flowstyle effect ripples false")
    try:
        for name, offset in (("above", .12), ("split", 0.), ("below", -.12)):
            y = 179 + 8 / 9 + offset
            c.call("camera", "pose", 0.5, y, 3.5, 180, 0, "--fov", 70)
            c.call("wait", 20)
            inspect(name)
            report[name]["eye_y"] = y
        c.command("flowstyle effect underwater false")
        c.call("wait", 12)
        inspect("no_line")
    finally:
        c.call("camera", "off")
        c.command("flowstyle effect underwater true")
    c.command("flowstyle effect ripples true")
    c.command("flowstyle effect droplets true")
    dip()
    inspect("immersed")
    with key(c, "space"):
        c.call("wait", 9)
    c.call("wait", 2)
    inspect("rise")
    c.call("wait", 56)
    inspect("dry")
    dip()
    c.command("tp @s 8.5 183 3.5")
    c.call("wait", 6)
    inspect("warp")
    c.command("flowstyle quality potato")
    c.command("flowstyle effect underwater false")
    dip()
    rise()
    inspect("potato")
    c.command("flowstyle effect droplets false")
    c.call("wait", 5)
    inspect("disabled")
    report["units"] = sum(volume(c.blocks((-8, 177, -8, 8, 179, 8))).values())
    checks = report["checks"] = {
        "dry_by_default": report["default"]["beads"] == report["default"]["exits"] == 0,
        "clean_underwater": report["immersed"]["beads"] == 0,
        "split_plane": 0 < report["split"]["line"] < 16,
        "contrast": report["above"]["line"] < report["below"]["line"],
        "only_at_surface": report["no_line"]["line"] == report["immersed"]["line"] == 0,
        "single_exit": report["rise"]["exits"] == report["dry"]["exits"] == 1,
        "rise": 0 < report["rise"]["beads"] <= 16,
        "evaporation": report["dry"]["beads"] == 0,
        "warp": report["warp"]["beads"] == 0 and report["warp"]["exits"] == 1,
        "independent": 0 < report["potato"]["beads"] <= 3 and report["potato"]["exits"] == 2,
        "disabled": report["disabled"]["beads"] == 0,
        "units": report["units"] == 17 * 17 * 3 * 8,
    }
    report["ok"] = all(checks.values())
    require(report["ok"], f"lens checks {checks}")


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

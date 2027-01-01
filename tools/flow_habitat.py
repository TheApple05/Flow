"""Exercise vegetation and fish in an empty creative world on stock Horizon.

The fixture overwrites a 32 by 40 test area at (-16,172,-20), changes the
weather and player mode, then adds six fish. Use a disposable world.
"""

import argparse
import json
from pathlib import Path

from flow_basin import Client, require
from flow_cove_run import status


def run(c, r):
    require(c.call("state")["gamemode"] == "creative", "requires a fresh world")
    c.command("gamemode spectator @s")
    c.command("tp @s 0.5 190 0.5 0 90")
    c.call("wait-for", "loaded", "--timeout", 60)
    for line in (
        "weather clear 800",
        "time set noon",
        "fill -16 172 -20 15 179 19 stone",
        "fill -16 180 -20 15 189 19 air",
        "fill -8 176 -8 8 176 8 sand",
        "fill -8 177 -8 8 179 8 water",
        "fill -4 177 -3 -2 177 3 seagrass",
        "flow shore -16 180 -20",
        "flow tide false",
        "flow waves 0",
        "flow shoreeffect rain false",
        "flow shoreeffect currents false",
        "flow shoreeffect trails true",
    ):
        c.command(line)
    c.call("wait", 20)
    start = r["start"] = status(c)
    require(start["plants"] == 21 and start["surveyed"] == 1280, "plant survey")
    require(start["stored"] == 17 * 17 * 3 * 4096, "plants changed initial volume")
    c.command("setblock -4 177 0 water")
    c.call("wait", 12)
    cut = r["cut"] = status(c)
    require(cut["plants"] == 20, "harvest did not clear resistance")
    c.command("setblock -4 177 0 seagrass")
    c.call("wait", 10)
    for x in (-1, 1, 3):
        for z, fish in ((-1, "salmon"), (1, "cod")):
            c.command(f"summon minecraft:{fish} {x + 0.5} 178.2 {z + 0.5}")
    c.call("wait", 4)
    c.command("flow splash 0 179 0")
    c.call("wait", 21)
    control = r["control"] = status(c)
    require(control["turns"] == 0, "fish pushed with currents off")
    require(control["plants"] == 21, "replanting failed")
    require(control["body_ml"] > 0, "no fish submerged")
    c.command("flow shoreeffect currents true")
    c.command("flow splash 0 179 0")
    c.call("wait", 16)
    moving = r["after_splash"] = status(c)
    require(moving["turns"] >= 2, "school did not react")
    c.call("wait", 30)
    end = r["end"] = status(c)
    require(end["fish_wakes"] > control["fish_wakes"], "no tail motion")
    for v in (cut, control, moving, end):
        require(v["stored"] == start["stored"] and v["edits"] == 0, "water drift")
        require(v["strides"] == v["strokes"] == v["coating"] == 0, "fish on foot")
    r["ok"] = True


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--ctl", required=True)
    p.add_argument("--socket", required=True)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--disposable", action="store_true", required=True)
    args = p.parse_args()
    c = Client(args.ctl, args.socket)
    with args.out.open("x", encoding="utf8") as f:
        report = {}
        try:
            run(c, report)
        finally:
            print(json.dumps(report, indent=2), file=f)


if __name__ == "__main__":
    main()

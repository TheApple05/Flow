"""Compare lake fog, illumination and steam above one controlled test pool.

This overwrites a disposable 32x40 patch, changes the clock and uses
creative water brushes. Screenshots share the same camera and stock assets.
"""

import argparse
import json
from pathlib import Path

from flow_basin import Client, require
from flow_cove_run import status
from flow_drift import marks


def run(c, report, folder):
    require(c.call("state")["gamemode"] == "creative", "requires a fresh creative world")
    c.command("gamemode spectator @s")
    c.command("tp @s 0.5 190 0.5 0 90")
    c.call("wait-for", "loaded", "--timeout", 60)
    for cmd in (
        "weather clear 800",
        "time set noon",
        "flowstyle smooth",
        "flowstyle quality high",
        "flowstyle drift 0",
        "fill -16 172 -20 15 179 19 stone",
        "fill -16 180 -20 15 189 19 air",
        "fill -8 176 -8 8 176 8 sand",
        "fill -8 177 -8 8 179 8 water",
        "flow shore -16 180 -20",
        "flow tide false",
        "flow waves 0",
        "flow shoreeffect rain false",
        "flow shoreeffect evaporation false",
        "flowstyle effect mist true",
        "flowstyle effect algae true",
        "tp @s 0.5 180.5 7.75",
    ):
        c.command(cmd)
    c.call("look-at", 0.5, 180.2, -1.5)
    c.call("key", "f1", "tap")
    c.call("wait", 44)
    before = report["before"] = status(c)
    require(before["stored"] == 17 * 17 * 3 * 4096, "pool volume")

    def see(name, ticks=9):
        c.call("wait", ticks)
        state = marks(c, False)
        require(state.keys() >= {"fog", "steam", "luminous"}, "incomplete atmosphere readings")
        report[name] = state
        c.call("screenshot", folder / (name + ".png"))
        return state

    def brush(key, value):
        c.command(f"flow brush 0 179 0 8 {key} {value}")

    def splash():
        for x in (-2, 0, 2):
            c.command(f"flow splash {x} 179 2")

    c.command("time set 50")
    dawn = see("dawn", 16)
    c.command("flowstyle effect mist false")
    hidden = see("disabled")
    c.command("flowstyle effect mist true")
    c.command("time set noon")
    day = see("noon", 14)
    brush("algae", 23)
    brush("organic", 7)
    brush("celsius", 20)
    c.command("time set midnight")
    c.call("wait", 17)
    splash()
    fresh = see("fresh", 3)
    c.call("wait", 64)
    brush("seawater", 100)
    quiet = see("coast", 72)
    splash()
    glow = see("disturbed", 3)
    cooling = see("rest", 100)
    c.command("flowstyle effect algae false")
    splash()
    off = see("no_glow", 4)
    c.command("time set noon")
    brush("seawater", 0)
    brush("celsius", 95)
    steam = see("thermal", 15)
    c.command("flowstyle quality potato")
    potato = see("potato")
    after = report["after"] = status(c)
    require(not after["error"] and before["stored"] == after["stored"]
            and before["edits"] == after["edits"], "brush or effects changed volume")
    require(dawn["fog"] > 0 and not hidden["fog"] and not day["fog"], "fog timing or switch")
    require(not fresh["luminous"] and glow["luminous"] > quiet["luminous"], "salt response")
    require(cooling["luminous"] < glow["luminous"] and not off["luminous"], "decay or switch")
    require(steam["steam"] > day["steam"], "steam did not respond to heat")
    require(not any(potato[k] for k in ("fog", "steam", "luminous")), "graphics limit")
    report["ok"] = True


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--ctl", required=True)
    p.add_argument("--socket", required=True)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--disposable", required=True, action="store_true")
    args = p.parse_args()
    c = Client(args.ctl, args.socket)
    with args.out.open("x", encoding="utf8") as f:
        report = {}
        try:
            run(c, report, args.out.parent)
        finally:
            print(json.dumps(report, indent=2), file=f)


if __name__ == "__main__":
    main()

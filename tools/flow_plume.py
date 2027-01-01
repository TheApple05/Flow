"""Exercise shore edits, composition samples and optional third-party queries.

Operate only on a throwaway copy of Cascade Cove. This changes the weather,
water mix, tide, supply and player position. Only operator commands are used.
"""

import argparse
import json
import re
from pathlib import Path

from flow_basin import Client, require
from flow_cove_run import status
from flow_review import feedback

POINT = "0 63 11"


def sample(c):
    text = feedback(c, f"composition {POINT}", "Water composition")
    fields = {k: float(v) for k, v in re.findall(r"(\w+)=(-?\d+(?:\.\d+)?)", text)}
    require({"celsius", "fresh", "silt", "algae", "tick"} <= set(fields), text)
    return fields


def brush(c, action, value, r=2):
    text = feedback(c, f"brush {POINT} {r} {action} {value}", f"Updated {action}")
    result = {k: int(v) for k, v in re.findall(r"(columns|units)=(-?\d+)", text)}
    require(result.get("columns", 0) > 0, text)
    return result


def exercise(c, out, addon):
    c.command("gamemode spectator @s")
    c.command("tp @s 0.5 66 11.5")
    c.call("wait-for", "loaded", "--timeout", 35)
    c.command("weather clear 12000")
    c.command("time set noon")
    for action in (
        "waves 0",
        "tide false",
        "dryfall",
        "shoreeffect rain false",
        "shoreeffect evaporation false",
    ):
        c.command("flow " + action)
        c.call("wait", 4)
    c.call("wait", 100)
    before = out["sealed"] = status(c)
    out["initial"] = sample(c)
    out["fill"] = brush(c, "add", 28)
    out["take"] = brush(c, "remove", 28)
    require(out["fill"]["units"] == 28 * out["fill"]["columns"], "fill short")
    require(out["fill"]["units"] == -out["take"]["units"], "withdrawal mismatch")
    feedback(c, f"brush {POINT} 9 add 32", "radius 0 to 8")
    feedback(c, f"mix {POINT} pollution 101", "0 to 100 percent")
    out["clear"] = brush(c, "silt", 0, 5)
    out["before"] = sample(c)
    out["plume"] = brush(c, "silt", 90, 4)
    out["heat"] = brush(c, "celsius", 35, 4)
    high = out["marked"] = sample(c)
    require(high["silt"] > 0.55 and high["celsius"] > 28, "no plume")
    if addon:
        cmd = c.command("lockkeeper chemistry " + POINT)
        line = next(s for s in cmd["chat"] if "Lockkeeper celsius=" in s)
        out["addon"] = {
            k: float(v) for k, v in re.findall(r"(\w+)=(-?\d+(?:\.\d+)?)", line)
        }
        require(abs(high["celsius"] - out["addon"]["celsius"]) < 2, "addon drift")
    c.command("flow splash " + POINT)
    c.call("wait", 210)
    low = out["later"] = sample(c)
    require(low["silt"] < high["silt"], "surface silt did not disperse")
    after = out["end"] = status(c)
    for k in ("stored", "feed", "in", "out", "rain", "evap", "edits"):
        require(after[k] == before[k], f"unaccounted {k}")
    require(low["tick"] > high["tick"], "stalled water")
    out["ok"] = True


def main():
    arg = argparse.ArgumentParser(description=__doc__)
    arg.add_argument("--ctl", required=True)
    arg.add_argument("--socket", required=True)
    arg.add_argument("--out", type=Path, required=True)
    arg.add_argument("--disposable", action="store_true", required=True)
    arg.add_argument("--lockkeeper", action="store_true")
    args = arg.parse_args()
    client = Client(args.ctl, args.socket)
    result = {}
    with args.out.open("x", encoding="utf8") as f:
        try:
            exercise(client, result, args.lockkeeper)
        finally:
            print(json.dumps(result, indent=2), file=f)


if __name__ == "__main__":
    main()

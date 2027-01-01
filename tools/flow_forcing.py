"""Exercise variable discharge, a local event and its shutdown on a throwaway Cove."""

import argparse
import json
import re
from pathlib import Path

from flow_basin import Client, require
from flow_cove_run import status
from flow_review import feedback


def controls(c, command):
    text = feedback(c, command, "Shore physics")
    return dict(re.findall(r"(\w+)=(-?\w+)", text))


def run(c, out):
    c.command("gamemode spectator @s")
    c.command("tp @s 2.8 65.1 10.9")
    c.call("wait-for", "loaded", "--timeout", 35)
    c.command("weather clear 12000")
    out["original"] = controls(c, "physics")
    require(out["original"]["frequency"] == "0", "spontaneous events must be off")
    for arg in (
        "tide false",
        "waves 0",
        "shoreeffect rain false",
        "shoreeffect evaporation false",
        "fall 0 175 -11",
    ):
        c.command("flow " + arg)
        c.call("wait", 4)
    supply = out["rates"] = []
    for rate in [4, 54, 160, 885]:
        control = controls(c, f"tune discharge {rate}")
        require(int(control["discharge"]) == rate, control)
        start = status(c)
        c.call("wait", 78)
        end = status(c)
        delta = end["feed"] - start["feed"]
        a, b = start["step"], end["step"]
        interval = 6 if rate == 4 else 1
        expected = (b // interval - a // interval) * interval * rate
        supply.append(
            {"rate": rate, "start": a, "end": b, "expected": expected, "actual": delta}
        )
        require(b > a and delta == expected, f"irregular fall at {rate}")
        require(end["stored"] - start["stored"] == delta, "source did not reconcile")
    out["rate_limits"] = feedback(c, "tune discharge 4097", "Use 1 to 4096")
    require(controls(c, "physics")["discharge"] == "885", "bad rate changed state")
    c.command("flow dryfall")
    c.call("wait", 4)
    start = out["sealed"] = status(c)
    event = out["event"] = controls(c, "event vortex 0 63 11 9 135 240")
    require(event["event"] == "vortex", "event did not start")
    c.call("wait", 65)
    active = out["mid"] = controls(c, "physics")
    require(0 < int(active["left"]) < int(event["left"]), "event did not advance")
    require(controls(c, "calm")["event"] == "off", "event did not stop")
    c.call("wait", 30)
    end = out["final"] = status(c)
    for k in ("stored", "feed", "rain", "edits", "in", "out", "evap"):
        require(start[k] == end[k], f"unaccounted {k}")
    for command in ("tide true", "waves 100", "fall 0 175 -11"):
        c.command("flow " + command)
    out["ok"] = True


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--ctl", required=True)
    p.add_argument("--socket", required=True)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--disposable", action="store_true", required=True)
    args = p.parse_args()
    c = Client(args.ctl, args.socket)
    report = {}
    with args.out.open("x", encoding="utf8") as file:
        try:
            run(c, report)
        finally:
            print(json.dumps(report, indent=2), file=file)


if __name__ == "__main__":
    main()

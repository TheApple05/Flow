"""Open a finite flume into a shaft sharing one wall with a detailed pond.

Requires an isolated creative world. Save and close after the first run,
then reopen the same world with --resume to test restored ownership.
"""
import argparse
import json
from pathlib import Path

from flow_basin import Client, require, volume
from flow_cove_run import status
from flow_review import feedback

FLUME = (16, 176, 0, 19, 182, 0)
SLOT = (15, 176, 0, 15, 176, 0)
POND = 7 * 7 * 2 * 4096


def build(c):
    for command in (
        "weather clear 800",
        "fill -16 172 -20 15 179 19 stone",
        "fill -16 180 -20 15 189 19 air",
        "fill -3 178 -3 3 179 3 water",
        "fill 16 175 -1 20 183 1 bedrock",
        "fill 16 176 0 16 182 0 air",
        "fill 18 181 0 19 182 0 air",
        "setblock 15 176 0 air",
        "flow shore -16 180 -20",
        "flow tide false",
        "flow waves 0",
        "flow shoreeffect rain false",
        "flow shoreeffect evaporation false",
    ):
        c.command(command)
    feedback(c, "auto true", "auto=true")
    c.command("fill 18 181 0 19 181 0 water")
    c.call("wait", 22)
    wet = volume(c.blocks(FLUME))
    require(wet == {(18, 181, 0): 8, (19, 181, 0): 8}, f"leaking gate {wet}")
    c.command("setblock 17 181 0 air")


def run(c, report, resume):
    require(c.call("state")["gamemode"] in ("creative", "spectator"), "use creative")
    c.command("gamemode spectator @s")
    c.command("tp @s 9 190 0")
    c.call("wait-for", "loaded", "--timeout", 60)
    if not resume:
        build(c)
    c.call("wait", 25)
    report["start"] = status(c)
    report["pond"] = feedback(c, "owner 0 179 0", "Flow shore")
    report["inlet_refused"] = feedback(c, "coast 0 179 0 true", "outside the detailed shore")
    report["samples"] = []
    for _ in range(24):
        c.call("wait", 8)
        wet = volume(c.blocks(FLUME))
        floor = wet.get((16, 176, 0), 0)
        report["samples"].append([sum(wet.values()), floor])
        require(sum(wet.values()) == 16, f"automatic gain or loss {wet}")
        require(not volume(c.blocks(SLOT)), "automatic water entered shore")
        if floor and len(report["samples"]) >= 4:
            break
    require(floor, f"shaft stayed dry {wet}")
    report["shaft"] = feedback(c, "owner 16 176 0", "Flow finite water")
    report["settings"] = feedback(c, "status", "auto=true")
    require("fault=false" in report["settings"], report["settings"])
    report["end"] = status(c)
    require(report["end"]["step"] > report["start"]["step"], "pond stalled")
    for k in ("start", "end"):
        require(report[k]["stored"] == POND, f"pond changed {report[k]}")
    if resume:
        c.command("setblock 15 176 0 stone")
        report["released"] = feedback(c, "unshore", "released to Horizon")
        report["overlap"] = feedback(c, "shore 0 180 -20", "overlaps this shore")
        feedback(c, "shore -16 180 -20", "Shore ")
        report["off"] = feedback(c, "disable", "auto=false")
        feedback(c, "surf", "Shore paused")
        report["on"] = feedback(c, "enable", "auto=true")
        c.call("wait", 30)
        report["reactivated"] = status(c)
    report["passed"] = True


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ctl", required=True)
    parser.add_argument("--socket", required=True)
    parser.add_argument("--disposable", action="store_true", required=True,
                        help="overwrites (-16,172,-20)..(20,189,19) and changes water modes")
    parser.add_argument("--resume", action="store_true")
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    report = {"resume": args.resume, "passed": False,
              "columns": ["automatic_eighths", "shaft_floor_eighths"]}
    with args.out.open("x", encoding="utf-8") as out:
        try:
            run(Client(args.ctl, args.socket), report, args.resume)
        finally:
            json.dump(report, out, indent=2)


if __name__ == "__main__":
    main()

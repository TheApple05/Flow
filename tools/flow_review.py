"""Check a live conversion on an isolated copy with no active region.

Overwrites the box (-13,217,-3)..(12,234,3). Requires a Flow operator.
The server creates the initial waterfall itself using ordinary fluid ticks.
"""

import argparse
import json
from pathlib import Path

from flow_basin import Client, require, volume

BOX = (-13, 217, -3, 12, 234, 3)
FALL = (-13, 217, -3, 3, 234, 3)
BUILD = (5, 217, -3, 12, 234, 3)


def corners(box):
    return " ".join(map(str, box))


def feedback(c, cmd, text):
    since = c.call("events", "--limit", 1)["last"]
    reply = c.command("flow " + cmd)
    for line in reply.get("chat", []):
        if text in line:
            return line
    c.call("wait", 6)
    lines = [
        event["text"]
        for event in c.call("events", "--since", since)["events"]
        if event["event"] == "chat"
    ]
    require(any(text in s for s in lines), f"{cmd} expected {text}, got {lines[-3:]}")
    return next(line for line in lines if text in line)


def run(c, report):
    require(
        c.call("state")["gamemode"] in ("creative", "spectator"),
        "use a new creative save",
    )
    c.command("gamemode spectator @s")
    c.command("tp @s -1 236 6")
    c.call("wait", 15)
    c.call("wait-for", "loaded", "--timeout", 45)
    require(
        c.call("state")["player"]["block_pos"] == [-1, 236, 6], "camera not positioned"
    )
    c.command("flow auto false")
    for cmd in (
        "weather clear",
        "fill " + corners(BOX) + " stone",
        "fill -12 229 0 -5 233 0 air",
        "fill -7 218 -2 2 233 2 air",
        "fill 6 218 -2 11 233 2 air",
        "setblock 9 217 1 sea_lantern",
        "setblock 8 229 0 water",
        "setblock -12 229 0 water",
    ):
        c.command(cmd)
    c.call("wait", 220)
    original = c.blocks(BUILD)
    require(any(v.startswith("water") for v in original.values()), "missing fountain")
    report["build"] = feedback(c, "preview " + corners(BUILD), "build")
    feedback(c, "adopt balanced", "Uncertain")
    require(original == c.blocks(BUILD), "preview changed the fountain")
    feedback(c, "keep", "normal Horizon")
    feedback(c, "region " + corners(BUILD), "protected")
    report["kept"] = feedback(c, "kept 1", "Vanilla rules")
    natural = c.blocks(FALL)
    require(
        any("level=8" in v for v in natural.values()),
        "vanilla waterfall never developed",
    )
    report["waterfall"] = feedback(c, "preview " + corners(FALL), "possible feeds")
    report["route"] = feedback(c, "inspect 1", "waterfall")
    c.command("setblock -3 222 1 dirt")
    feedback(c, "adopt balanced", "changed")
    c.command("setblock -3 222 1 air")
    c.call("wait", 10)
    feedback(c, "preview " + corners(FALL), "possible feeds")
    feedback(c, "adopt balanced", "springs=1")
    c.call("wait", 20)
    report["feed"] = feedback(c, "feed 1", "[-12, 229, 0]")
    report["start"] = c.status()
    c.command("flow rate -12 229 0 5")
    c.call("wait", 90)
    report["resupplied"] = c.status()
    require(
        report["resupplied"]["supplied"] > report["start"]["supplied"],
        "no inflow during dry weather",
    )
    c.command("flow remove -12 229 0")
    c.call("wait", 8)
    off = report["off"] = c.status()
    require(off["springs"] == 0, "protection not removed")
    c.call("wait", 90)
    dry = report["dry"] = c.status()
    require(dry["supplied"] == off["supplied"], "removed feed kept running")
    require(
        dry["units"] + dry["sealed"] == off["units"] + off["sealed"],
        "water drifted with no supply",
    )
    wet = volume(c.blocks(FALL))
    require(sum(wet.values()) == dry["units"], "in-world storage disagrees with server")
    require(original == c.blocks(BUILD), "protected fountain changed")
    c.command("flow rate -12 229 0 2")
    c.call("wait", 8)
    report["final"] = c.status()
    require(report["final"]["springs"] == 1, "failed to restore source")
    report["ok"] = True


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--ctl", required=True)
    p.add_argument("--socket", required=True)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--disposable", action="store_true", required=True)
    args = p.parse_args()
    report = {}
    with args.out.open("x", encoding="utf-8") as out:
        try:
            run(Client(args.ctl, args.socket), report)
        finally:
            print(json.dumps(report, indent=2), file=out)
    print(
        "Reviewed vanilla waterfall, protected build, stale edit, source removal and volume passed"
    )


if __name__ == "__main__":
    main()

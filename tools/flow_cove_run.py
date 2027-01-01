"""Exercise a running, disposable Cascade Cove and independently check its water balance."""

import argparse
import json
import re
from pathlib import Path

from flow_basin import Client, require, volume
from flow_cove_sites import DAM, TANK


def status(c):
    since = c.call("events", "--limit", 1)["last"]
    lines = c.command("flow surf").get("chat", [])
    if not any("stored=" in row for row in lines):
        c.call("wait-for", "chat", "stored=", "--since", since, "--timeout", 8)
        lines = [
            ev["text"]
            for ev in c.call("events", "--since", since)["events"]
            if ev["event"] == "chat"
        ]
    line = next(row for row in lines if "stored=" in row)
    numbers = {k: int(v) for k, v in re.findall(r"\b(\w+)=(-?\d+)(?![\d.])", line)}
    hit = re.search(r"\bimpact=\[(-?\d+),\s*(-?\d+),\s*(-?\d+)\]", line)
    if hit:
        for axis, value in zip("xyz", hit.groups()):
            numbers[f"impact_{axis}_cm"] = int(value)
    require("Shore active" in line, line)
    balance = (
        sum(numbers[k] for k in ["start", "feed", "rain", "in", "edits"])
        - numbers["out"]
        - numbers["evap"]
    )
    require(balance == numbers["stored"] and numbers["error"] == 0, line)
    print(line, flush=True)
    return numbers


def exercise(c, report):
    report["start"] = status(c)
    c.call("wait", 120)
    wet = report["running"] = status(c)
    require(wet["step"] > report["start"]["step"], "stalled simulation")
    require(
        wet["impacts"] > 0 and wet["splashes"] > 0 and wet["joined"] > 0,
        "incomplete waterfall or surf",
    )
    for command in (
        "dryfall",
        "waves 0",
        "tide false",
        "shoreeffect rain false",
        "shoreeffect evaporation false",
    ):
        c.command("flow " + command)
        c.call("wait", 3)
    sealed = report["closed"] = status(c)
    c.command("flow splash 0 63 10")
    c.call("wait", 145)
    quiet = report["closed_after_splash"] = status(c)
    for key in ("stored", "feed", "in", "out", "edits", "rain", "evap"):
        require(quiet[key] == sealed[key], f"isolated {key} changed")
    require(quiet["step"] > sealed["step"], "closed basin stalled")
    for command in ("fall 0 175 -11", "tide true", "waves 100"):
        c.command("flow " + command)
        c.call("wait", 3)
    c.call("wait", 150)
    running = report["restored"] = status(c)
    require(
        running["feed"] > quiet["feed"] and running["impacts"] > quiet["impacts"],
        "waterfall did not restart",
    )
    require(
        running["out"] > quiet["out"] and running["in"] > quiet["in"],
        "surf did not restart",
    )


def gates(c, guest=None):
    out = {}
    for place, box, wall, total, aperture, opening, closing in [
        ("dam", DAM, -99, 4488, (-99, 69, 18), "open", "close"),
        ("lab", TANK, 104, 800, (104, 71, 18), "equalize", "divide"),
    ]:
        for user in (c, guest) if guest else (c,):
            user.command("flow show " + place)
            user.call("wait", 15)
            user.call("wait-for", "loaded", "--timeout", 45)
        initial = c.blocks(box)
        require(
            sum(volume(initial).values()) == total,
            "use the fresh showcase with the reservoir closed",
        )
        solid = {
            p: v
            for p, v in initial.items()
            if p[0] != wall and not v.startswith("water")
        }
        observations = out[place] = []
        for action, ticks, actor in [
            (opening, 36, guest or c),
            (closing, 28, c),
            (opening, 125, c),
            (closing, 56, guest or c),
        ]:
            actor.command("flow show " + action)
            c.call("wait", ticks)
            server = c.status()
            require(
                server["units"] == total, f"{place} {action}: server budget {server}"
            )
            readings = []
            for user in (c, guest) if guest else (c,):
                blocks = user.blocks(box)
                wet = volume(blocks)
                require(
                    sum(wet.values()) == total,
                    f"{place} {action}: client budget {sum(wet.values())}",
                )
                require(
                    all(blocks.get(p) == v for p, v in solid.items()),
                    "changed a solid outside the gate",
                )
                require(
                    (blocks.get(aperture) == initial[aperture]) == (action == closing),
                    "wrong gate setting",
                )
                below = sum(v for p, v in wet.items() if p[0] > wall)
                require(below > 0, "no downstream water")
                readings.append(below)
            if action == closing:
                require(
                    len(set(readings)) == 1,
                    "settled clients disagree about stored volume downstream",
                )
            row = {
                "action": action,
                "downstream": readings,
                "server": server["units"],
                "steps": server["steps"],
            }
            observations.append(row)
            print(place, row, flush=True)
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ctl", required=True)
    parser.add_argument("--socket", required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument(
        "--gates", action="store_true", help="test both showcase gates on a fresh copy"
    )
    parser.add_argument(
        "--observer-socket", help="second operator for the showcase gate test"
    )
    parser.add_argument("--disposable", action="store_true", required=True)
    args = parser.parse_args()
    c = Client(args.ctl, args.socket)
    report = {}
    with args.out.open("x", encoding="utf8") as log:
        try:
            if args.gates:
                require(args.socket != args.observer_socket, "use independent clients")
                g = (
                    Client(args.ctl, args.observer_socket)
                    if args.observer_socket
                    else None
                )
                report["gates"] = gates(c, g)
            else:
                exercise(c, report)
            report["ok"] = True
        finally:
            print(json.dumps(report, indent=2), file=log)


if __name__ == "__main__":
    main()

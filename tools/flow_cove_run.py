"""Exercise a running, disposable Cascade Cove and independently check its water balance."""

import argparse
import json
import re
from pathlib import Path

from flow_basin import Client, require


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
    numbers = {k: int(v) for k, v in re.findall(r"\b(\w+)=(-?\d+)", line)}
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
        "effect rain false",
        "effect evaporation false",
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


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ctl", required=True)
    parser.add_argument("--socket", required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--disposable", action="store_true", required=True)
    args = parser.parse_args()
    c = Client(args.ctl, args.socket)
    report = {}
    with args.out.open("x", encoding="utf8") as log:
        try:
            exercise(c, report)
            report["ok"] = True
        finally:
            print(json.dumps(report, indent=2), file=log)


if __name__ == "__main__":
    main()

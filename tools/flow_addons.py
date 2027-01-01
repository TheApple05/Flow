"""Exercise all four API levels on a disposable Cove with all three examples installed.

Seals the pool, moves its water and tests owner permission changes. Requires a
Flow operator with the Tideglass client. Relaunch a fresh copy to reset the scene.
"""

import argparse
import json
import re
from pathlib import Path

from flow_basin import Client, require
from flow_cove_run import status
from flow_review import feedback


def reply(c, command, prefix):
    since = c.call("events", "--limit", 1)["last"]
    lines = c.command(command).get("chat", [])
    if not any(prefix in s for s in lines):
        c.call("wait-for", "chat", prefix, "--since", since, "--timeout", 8)
        lines = [
            event["text"]
            for event in c.call("events", "--since", since)["events"]
            if event["event"] == "chat"
        ]
    line = next(s for s in lines if prefix in s)
    return {k: float(v) for k, v in re.findall(r"\b(\w+)=(-?\d+(?:\.\d+)?)", line)}


def run(c, report, photo):
    require(c.call("state")["gamemode"] in ("creative", "spectator"), "use a test copy")
    c.command("gamemode spectator @s")
    c.command("tp @s 0.5 65 11.5")
    c.call("wait-for", "loaded", "--timeout", 45)
    c.call("wait", 40)
    status(c)
    feedback(c, "extensions false", "writes=false")
    for cmd in (
        "dryfall",
        "waves 0",
        "tide false",
        "shoreeffect rain false",
        "shoreeffect evaporation false",
    ):
        c.command("flow " + cmd)
    c.call("wait", 50)
    before = report["sealed"] = status(c)
    source = "0 63 11"
    pump = f"lockkeeper pump {source} 3 63 11 256"
    hull = f"lockkeeper ballast {source} 65"
    report["core"] = reply(c, f"flow sample {source}", "Flow gauge")
    report["gauge"] = reply(c, f"lockkeeper gauge {source}", "Lockkeeper head=")
    report["chemistry"] = reply(
        c, f"lockkeeper chemistry {source}", "Lockkeeper celsius="
    )
    require(report["core"]["depth"] > 0 and report["gauge"]["depth"] > 0, "dry gauge")
    require(0 <= report["chemistry"]["fresh"] <= 1, "bad chemistry sample")
    reply(c, pump, "Lockkeeper read-only")
    reply(c, hull, "Lockkeeper read-only")
    report["writes_denied"] = True
    report["start"] = reply(c, "estuary status", "Estuary steps=")
    try:
        feedback(c, "extensions true", "writes=true")
        report["pump"] = reply(c, pump, "Lockkeeper moved=")
        require(report["pump"]["moved"] == 256, "pump transfer short")
        report["hull"] = reply(c, hull, "Lockkeeper displaced=")
        require(0 < report["hull"]["displaced"] <= 1.9, "hull did not engage")
        c.call("wait", 32)
        active = report["active"] = reply(c, "estuary status", "Estuary steps=")
        for field in ("steps", "proposed"):
            require(active[field] > report["start"][field], f"missing phase {field}")
    finally:
        feedback(c, "extensions false", "writes=false")
    reply(c, pump, "Lockkeeper read-only")
    stopped = report["stopped"] = reply(c, "estuary status", "Estuary steps=")
    above = report["above"] = reply(c, "tideglass status", "Tideglass samples=")
    c.command("tp @s 2.5 59 17.5")
    c.call("wait", 8)
    c.call("look-at", 0, 63, 3)
    c.call("wait", 36)
    below = report["below"] = reply(c, "tideglass status", "Tideglass samples=")
    if photo:
        c.call("screenshot", photo.resolve())
    require(below["underwater"] > above["underwater"], "missing wet optic event")
    require(
        stopped == reply(c, "estuary status", "Estuary steps="),
        "simulation still posting",
    )
    end = report["after"] = status(c)
    for k in ["stored", "edits", "in", "out", "rain", "evap", "feed"]:
        require(end[k] == before[k], f"closed pool changed {k}")
    report["ok"] = True


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ctl", required=True)
    parser.add_argument("--socket", required=True)
    parser.add_argument("--report", type=Path, required=True)
    parser.add_argument("--photo", type=Path)
    parser.add_argument("--disposable", action="store_true", required=True)
    args = parser.parse_args()
    if args.photo and args.photo.exists():
        parser.error("choose a new screenshot path")
    report = {"ok": False}
    with args.report.open("x", encoding="utf-8") as out:
        try:
            run(Client(args.ctl, args.socket), report, args.photo)
        finally:
            json.dump(report, out, indent=2)
            out.write("\n")


if __name__ == "__main__":
    main()

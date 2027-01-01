"""Check ordinary rain collectors and a finite sponge in a closed Flow pool.

Use a clean disposable creative save with default rules. Reopen the same
save and pass --resume for the second half. Replaces blocks and biomes
between (-16,172,-20) and (15,207,19). No custom items or add-ons needed.
"""
import argparse
import json
import re
from pathlib import Path

from flow_basin import Client, require, volume
from flow_cove_run import status

FULL = 9 * 9 * 3 * 4096
DRY = FULL - 64 * 4096
SPONGE = (0, 180, 0, 0, 180, 0)
COLLECTORS = (-16, 195, -16, 15, 195, 15)


def collectors(c):
    states = c.blocks(COLLECTORS)
    require(len(states) == 1024, "incomplete collector survey")
    count = [0, 0]
    levels = [0, 0]
    for (_, _, z), state in states.items():
        if state.split("[")[0] == "cauldron":
            continue
        match = re.fullmatch(r"water_cauldron(?:\[level=([123])\])?", state)
        require(match, f"unexpected collector state {state}")
        count[z >= 0] += 1
        levels[z >= 0] += int(match.group(1) or 1)
    return dict(open=count[0], sheltered=count[1], open_levels=levels[0], roof_levels=levels[1])


def rain(c, report):
    for cmd in (
        "fillbiome -16 188 -16 15 207 15 plains",
        "fill -16 194 -16 15 194 15 stone",
        "fill -16 195 -16 15 195 15 cauldron",
        "fill -16 199 0 15 199 15 stone",
        "tp @s 0.5 200 2.5",
        "gamemode creative @s",
    ):
        c.command(cmd)
    c.call("wait", 24)
    report["clear"] = collectors(c)
    require(not any(report["clear"].values()), "collector filled during setup")
    c.command("weather rain 600")
    c.call("wait", 55)
    # Increase the number of stock precipitation samples without creating
    # any water by command. Leave both halves in the same simulation area.
    c.command("gamerule random_tick_speed 24")
    samples = report["showers"] = []
    try:
        for _ in range(6):
            c.call("wait", 90)
            samples.append(collectors(c))
            require(samples[-1]["roof_levels"] == 0, "water passed the roof")
            if samples[-1]["open"] >= 3:
                break
    finally:
        c.command("gamerule random_tick_speed 3")
        c.command("weather clear 700")
        c.command("gamemode spectator @s")
    require(samples[-1]["open"] > 0, "rain missed every exposed collector")


def check_sponge(c, report, resume):
    c.command("tp @s 0.5 184 9.5")
    c.call("wait", 12)
    c.call("look-at", 0.5, 179, 0.5)
    if not resume:
        for command in (
            "fill -16 172 -20 15 179 19 stone",
            "fill -16 180 -20 15 189 19 air",
            "fill -4 177 -4 4 179 4 water",
            "flow shore -16 180 -20",
            "flow tide false", "flow waves 0",
            "flow shoreeffect rain false", "flow shoreeffect evaporation false",
            "flow shoreeffect groundwater false",
        ):
            c.command(command)
        c.call("wait", 42)
        report["full"] = status(c)
        require(report["full"]["rain"] == 0, "rain still reaching the sponge control")
        require(report["full"]["stored"] == FULL, "closed pool setup")
        wet = volume(c.blocks((-4, 177, -4, 4, 179, 4)))
        require(len(wet) == 243 and min(wet.values()) == 8, "partial starting pool")
        c.command("setblock 0 180 0 sponge")
    c.call("wait", 38)
    report["block"] = c.blocks(SPONGE).get(SPONGE[:3])
    require(report["block"] == "wet_sponge", report["block"])
    report["after"] = status(c)
    c.call("wait", 80)
    report["later"] = status(c)
    for key in ("after", "later"):
        v = report[key]
        require(v["stored"] == DRY and v["edits"] == -64 * 4096, f"sponge balance {v}")
    require(report["later"]["step"] > report["after"]["step"], "stopped water")
    if resume:
        c.command("setblock 0 180 0 air")
        c.call("wait", 24)
        report["removed"] = status(c)
        require(report["removed"]["stored"] == DRY, "wet sponge credited twice")


def run(c, report, resume):
    require(c.call("state")["gamemode"] in ("creative", "spectator"), "use creative")
    c.command("gamemode spectator @s")
    c.command("tp @s 0.5 200 2.5")
    c.call("wait-for", "loaded", "--timeout", 60)
    c.command("weather clear 700")
    if resume:
        c.call("wait", 32)
        report["reopened"] = collectors(c)
        require(report["reopened"]["open"] > 0 and not report["reopened"]["sheltered"],
                "rain collection did not survive reload")
    else:
        rain(c, report)
        # Weather strength decays over many ticks after the command. Let
        # that transition finish before placing a closed mass control.
        c.call("wait", 140)
    check_sponge(c, report, resume)
    report["passed"] = True


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--ctl", required=True)
    p.add_argument("--socket", required=True)
    p.add_argument("--resume", action="store_true")
    p.add_argument("--disposable", action="store_true", required=True)
    p.add_argument("--out", type=Path, required=True)
    args = p.parse_args()
    report = dict(resume=args.resume, passed=False)
    with args.out.open("x", encoding="utf-8") as f:
        try:
            run(Client(args.ctl, args.socket), report, args.resume)
        finally:
            json.dump(report, f, indent=2)


if __name__ == "__main__":
    main()

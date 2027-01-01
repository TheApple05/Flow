"""Six modes, five protected builds and a measured infinite well.

Use only an isolated new creative world. Overwrites -14 218 -2 to 14 225 10.
Save, close and reopen the world before using --resume on the same copy.
"""
import argparse
import json
import re
from pathlib import Path

from flow_basin import Client, require, volume
from flow_review import corners, feedback

SITES = dict(generator=-12, farm=-6, elevator=0, redstone=6, build=12)
WELL = (-13, 219, -1, -12, 219, 0)
BASIN = (-4, 218, 5, 4, 222, 10)
MODES = ("visual", "enhanced", "balanced", "realistic", "simulation", "custom")


def site(x):
    return (x - 2, 218, -2, x + 2, 225, 2)


def build(c):
    for cmd in (
        "flow auto false",
        "weather clear 900",
        "time set noon",
        "fill -14 218 -2 14 225 2 stone",
        "fill -14 220 -2 14 225 2 air",
        "fill " + corners(WELL) + " water",
        "setblock -7 219 0 water",
        "setblock -6 219 0 farmland[moisture=7]",
        "setblock -6 220 0 wheat[age=7]",
        "fill -1 219 -1 1 224 1 glass",
        "fill 0 219 0 0 224 0 water",
        "setblock 0 218 0 soul_sand",
        "setblock 5 219 0 water",
        "setblock 6 219 0 piston[facing=up]",
        "setblock 7 219 0 redstone_block",
        "fill 10 219 -2 14 219 2 quartz_block",
        "fill 11 219 -1 13 219 1 air",
        "setblock 12 218 0 sea_lantern",
        "setblock 12 223 0 water",
        "fill " + corners(BASIN) + " stone",
        "fill -3 219 6 3 222 9 air",
        "fill -3 219 6 3 219 9 water",
    ):
        c.command(cmd)
    c.call("wait", 130)


def read(c, cmd="kept 1"):
    line = feedback(c, cmd, "refill=")
    totals = {k: int(n) for k, n in re.findall(r"\b(\w+)=(-?\d+)", line)}
    require(totals.keys() >= {"net", "other_out", "flow_in", "refill", "formed"}, line)
    return totals


def well(c):
    return sum(volume(c.blocks(WELL)).values())


def buildings(c):
    results = {}
    for name, x in SITES.items():
        states = c.blocks(site(x))
        if name == "generator":
            count = well(c)
        else:
            target = {"farm": "wheat", "redstone": "piston_head",
                      "elevator": "bubble_column", "build": "water"}[name]
            count = sum(s.split("[")[0] == target for s in states.values())
        results[name] = count
    return results


def draw(c, log):
    before = log["before"] = read(c)
    log["initial_eighths"] = well(c)
    c.command("setblock -13 219 -1 air")
    c.call("wait", 48)
    log["final_eighths"] = well(c)
    after = log["after"] = read(c)
    log["accounted"] = (
        log["initial_eighths"] == log["final_eighths"] == 32
        and after["net"] == before["net"]
        and after["formed"] == before["formed"] + 1
        and after["flow_in"] == before["flow_in"] + 8
        and after["other_out"] == before["other_out"] + 8
    )


def run(c, log, resume=False):
    require(c.call("state")["gamemode"] in ("spectator", "creative"), "isolated save only")
    c.command("gamemode spectator @s")
    c.command("tp @s 0 228 6")
    c.call("wait", 20)
    c.call("wait-for", "loaded", "--timeout", 60)
    require(c.call("state")["player"]["block_pos"] == [0, 228, 6], "camera not positioned")

    if resume:
        log["policy"] = feedback(c, "rules", "Flow Custom.")
        log["reopened"] = read(c)
        require(log["reopened"]["formed"] == len(MODES), "formation record lost")
        require(log["reopened"]["other_out"] == len(MODES) * 8, "draws lost")
        draw(c, log)
        require(log["accounted"], "well failed on restart")
        log["lifetime"] = read(c, "rules")
        feedback(c, "release -13 219 -1", "Site released")
        require(read(c, "rules") == log["lifetime"], "history lost on release")
        require(read(c)["formed"] == 0, "released site's record shifted into farm")
        feedback(c, "preview " + corners(site(-12)), "generator")
        feedback(c, "keep", "normal Horizon")
        require(read(c, "kept 5")["formed"] == 0, "previous reading inherited")
    else:
        build(c)
        log["structures"] = buildings(c)
        require(all(log["structures"].values()), "a structure was not built")
        log["previews"] = {}
        for kind, x in SITES.items():
            area = corners(site(x))
            original = c.blocks(site(x))
            log["previews"][kind] = feedback(c, "preview " + area, kind)
            feedback(c, "adopt balanced", "Uncertain")
            require(c.blocks(site(x)) == original, "risk preview changed blocks")
            feedback(c, "keep", "normal Horizon")
            feedback(c, "region " + area, "protected")

        feedback(c, "region " + corners(BASIN), "Flow ")
        c.call("wait", 30)
        feedback(c, "apply simulation", "consequences")
        trials = log["modes"] = {}
        for mode in MODES:
            trial = trials[mode] = {}
            trial["warning"] = feedback(c, "mode " + mode, "A flood cannot be undone")
            feedback(c, "apply " + mode, "Flow ")
            c.call("wait", 12)
            trial["policy"] = feedback(c, "rules", "Flow " + mode.capitalize() + ".")
            if mode in ("visual", "enhanced"):
                trial["disabled"] = feedback(c, "status", "disabled")
                feedback(c, "spring 0 219 6", "preserves vanilla mechanics")
            else:
                trial["basin"] = c.status()
            draw(c, trial)
            trial["builds"] = buildings(c)
        base, real, full, custom = (trials[m]["basin"]["effects"] for m in MODES[2:])
        checks = log["checks"] = {
            "nonphysical": all("disabled" in trials[m] for m in MODES[:2]),
            "distinct_presets": base != real and base & real == base and real != full
                                and real & full == real,
            "custom_keeps_settings": custom == full,
            "well": all(t["accounted"] for t in trials.values()),
            "structures": all(t["builds"] == log["structures"] for t in trials.values()),
            "six_draws": read(c, "rules")["formed"] == len(MODES),
        }
        require(all(checks.values()), f"mode checks {checks}")
    log["ok"] = True


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--ctl", required=True)
    p.add_argument("--socket", required=True)
    p.add_argument("--out", required=True, type=Path)
    p.add_argument("--disposable", action="store_true", required=True)
    p.add_argument("--resume", action="store_true")
    args = p.parse_args()
    log = {}
    with args.out.open("x", encoding="utf-8") as out:
        try:
            run(Client(args.ctl, args.socket), log, args.resume)
        finally:
            print(json.dumps(log, indent=2), file=out)
    print("Modes and protected well passed", "after restart" if args.resume else "before restart")


if __name__ == "__main__":
    main()

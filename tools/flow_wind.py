"""Compare identical still pools with and without an upwind bluff.

Use a disposable fresh creative world. Overwrites a 32 by 40 patch, sets
time, weather and spectator mode, and steps the simulation clock.
"""

import argparse
import json
from pathlib import Path
import re

from flow_basin import Client, require
from flow_cove_run import status
from flow_drift import marks
from flow_review import feedback


def run(c, report, folder):
    require(c.call("state")["gamemode"] == "creative", "requires fresh creative world")
    c.command("gamemode spectator @s")
    c.command("tp @s 0.5 190 0.5 0 90")
    c.call("wait-for", "loaded", "--timeout", 60)
    for cmd in (
        "weather clear 800", "time set noon", "flowstyle smooth",
        "flowstyle quality high", "flowstyle drift 0",
        "fill -16 172 -20 15 179 19 stone",
        "fill -16 180 -20 15 189 19 air",
        "fill -7 177 -13 14 179 -3 water",
        "fill -7 177 3 14 179 13 water",
        "fill -8 180 -13 -8 181 -3 stone",
        "tp @s 15.5 192 0.5",
        "flow shore -16 180 -20",
        "flow tide false", "flow waves 0", "flow shoreeffect rain false",
        "flow shoreeffect evaporation false",
    ):
        c.command(cmd)
    c.call("look-at", 0.5, 179.5, 0.5)
    c.call("key", "f1", "tap")
    c.call("wait", 38)

    def sample(z):
        line = feedback(c, f"sample 2 179 {z}", "Flow gauge")
        vector = re.search(r"velocity=\[([^\]]+)\]", line)
        require(vector and "loaded=true" in line, line)
        return [float(x) for x in vector[1].split(",")]

    def measure(name):
        a = report[name] = {"balance": status(c), "sheltered": sample(-8),
                            "exposed": sample(8), "draw": marks(c, False)}
        c.call("screenshot", folder / (name + ".png"))
        require(a["balance"]["stored"] == 2 * 22 * 11 * 3 * 4096, "closed pool changed")
        require(status(c)["step"] == a["balance"]["step"], "clock moved during sampling")
        return a["sheltered"][0], a["exposed"][0]

    def step(ticks):
        c.command(f"tick step {ticks}")
        c.call("wait", ticks + 12)

    c.command("tick freeze")
    try:
        c.call("wait", 6)
        require(measure("calm") == (0., 0.), "unexpected current at rest")
        reply = feedback(c, "tune windx 120", "Shore physics")
        require("windx=120" in reply, "no wind")
        step(15)
        lee, clear = measure("east")
        require(clear > 0.02 and abs(lee) < 0.4 * clear, "bank did not shelter the water")
        reply = feedback(c, "tune windx -120", "Shore physics")
        require("windx=-120" in reply, "no reversed wind")
        step(26)
        left, right = measure("west")
        require(left < -0.02 and right < -0.01, "wind did not reverse both currents")
        report["ok"] = True
    finally:
        c.command("flow tune windx 0")
        c.command("tick unfreeze")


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

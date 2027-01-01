"""Use a real held bucket and interrupt a live 112-block fall.

Run only as an operator on a separate copy of the unmodified showcase. Replaces
the selected item, changes weather and mode and temporarily places 198 blocks.
"""

import argparse
import json
from pathlib import Path

from flow_basin import Client, require
from flow_cove_run import shelf_volume, status
from flow_review import feedback

SHELF = (-5, 124, -10, 5, 125, -2)


def contacts(c, report):
    c.command("gamemode spectator @s")
    c.command("tp @s 0.5 65 11.5")
    c.call("wait-for", "loaded", "--timeout", 35)
    for rule in ("evaporation false", "rain true", "groundwater true"):
        c.command("flow shoreeffect " + rule)
    start = status(c)
    c.command("weather rain 6000")
    c.call("wait", 150)
    report["rain"] = status(c)
    report["phases"] = feedback(c, "phases", "Shore phases")
    c.command("weather clear 12000")
    c.command("flow shoreeffect rain false")
    c.command("flow shoreeffect groundwater false")
    require(report["rain"]["rain"] > start["rain"], "missing rainfall")
    c.command("gamemode creative @s")
    c.call("wait", 5)
    c.command("tp @s 0.5 62 11.5")
    c.call("wait", 16)
    report["body"] = status(c)
    require(report["body"]["pushes"] > start["pushes"], "no force on swimmer")
    require(report["body"]["body_ml"] > 0, "missing submerged body")
    c.command("tp @s 0.5 64.3 11.5")
    c.call("wait", 3)
    c.command("item replace entity @s weapon.mainhand with bucket 1")
    c.call("wait", 4)
    c.call("look-at", 0.5, 58, 11.5)
    c.call("key", "shift", "down")
    try:
        c.call("wait", 4)
        report["before"] = status(c)
        c.call("use-item")
        c.call("wait", 6)
    finally:
        c.call("key", "shift", "up")
    report["dip"] = status(c)
    report["bucket"] = c.call("inventory")["held"]["components"]
    require("flow:measure_v1" in report["bucket"], "no bucket measure")
    c.call("wait", 6)
    c.call("use-item")
    c.call("wait", 8)
    report["pour"] = status(c)
    require(
        report["dip"]["edits"] + 256
        == report["before"]["edits"]
        == report["pour"]["edits"],
        "bucket did not return the measured water",
    )


def intercept(c, report):
    c.command("gamemode spectator @s")
    c.command("tp @s 8.5 123.5 0.5")
    c.call("wait", 15)
    c.call("wait-for", "loaded", "--timeout", 35)
    c.call("look-at", 0, 125, -8)
    before = report["pool"] = status(c)
    require(not c.blocks(SHELF), "would replace existing construction")
    # Rain and splash water on neighbouring rocks can outlast the experiment.
    # Select only the layer resting on the top face of this temporary shelf.
    x0, _, z0, x1, top, z1 = SHELF
    layer = (x0, top + 1, z0, x1, top + 1, z1)
    dry = {"cells": 0, "units": 0, "fresh": 0}
    if "shelves" in before:
        report["initial_layer"] = shelf_volume(c, layer)
        require(report["initial_layer"] == dry, "test layer already wet")
    box = " ".join(map(str, SHELF))
    c.command("fill " + box + " stone keep")
    try:
        c.call("wait", 95)
        require(len(c.blocks(SHELF)) == 198, "incomplete shelf")
        rock = report["rock"] = status(c)
        require(rock["impact_y_cm"] > 6200, "fall passed through the shelf")
        require(rock["impacts"] > before["impacts"], "no new impacts")
        if "shelves" in rock:
            wet = report["wet_layer"] = shelf_volume(c, layer)
            require(wet["units"] > 0 and wet["cells"] > 1, "dry shelf")
            report["upper_gauge"] = feedback(c, "sample 0 126 -6", "Flow gauge")
            report["lower_gauge"] = feedback(c, "sample 0 63 -6", "Flow gauge")
            require(
                "surface=126." in report["upper_gauge"]
                and "surface=126." not in report["lower_gauge"],
                "merged surfaces",
            )
    finally:
        c.command("fill " + box + " air replace stone")
    c.call("wait", 142)
    after = report["restored"] = status(c)
    require(not c.blocks(SHELF), "shelf still present")
    if "shelves" in rock:
        report["restored_layer"] = shelf_volume(c, layer)
        require(report["restored_layer"] == dry, "water held without support")
    require(
        abs(after["impact_y_cm"]) < 500 and after["impacts"] > rock["impacts"],
        "water did not return to pool level",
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
    with args.out.open("x", encoding="utf8") as out:
        try:
            contacts(c, report)
            intercept(c, report)
            report["ok"] = True
        finally:
            print(json.dumps(report, indent=2), file=out)


if __name__ == "__main__":
    main()

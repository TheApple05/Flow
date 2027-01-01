"""Compare the wet canopy after returning to a three-day Cascade Cove.

Start with a disposable copy of the released world. Supply only the validated
shore.bin from flow_expedition.py's completed return. Neither input is edited.
"""

import argparse
import hashlib
import json
from pathlib import Path

import numpy as np
from PIL import Image

from flow_basin import require
from flow_cove_run import status
from flow_cove_server import install
from flow_loopback import PLAYERS, instance
from flow_recovery import receipt
from flow_water_check import read

EYE = (2.8, 65.1, 10.9)
TARGET = (0.5, 113, -9)
SIZE = (1024, 576)


def hits(m):
    return m["left"] + m["right"]


def metrics(path):
    # Fixed masks on the flanks of the original view. Ignore sky,
    # the central jet and the lower HUD region. Count intense blue-green
    # transmission, not ordinary desaturated stone or dark green leaves.
    with Image.open(path) as im:
        require(im.size == SIZE, "camera dimensions")
        rgb = np.asarray(im.convert("RGB"), dtype=np.int16)
    r, g, b = rgb.transpose(2, 0, 1)
    cyan = (r < 36) & (g - r > 54) & (b - g >= 6) & (g < 205)
    curtain = rgb[270:524, 473:549]
    return {
        "left": int(cyan[160:528, :370].sum()),
        "right": int(cyan[160:528, 665:].sum()),
        "bright_core": int((curtain.min(axis=2) > 146).sum()),
        "sha256": hashlib.sha256(path.read_bytes()).hexdigest(),
    }


def run(a, report):
    report["build"] = receipt(a.client)
    player = a.output / PLAYERS[0]
    world = player / "saves/CascadeCove"
    report["world"] = install(a.showcase, world)
    data = a.save.read_bytes()
    original = read(data)
    report["input"] = {k: original[k] for k in ("sha256", "step", "stored", "shelves")}
    require(original["shelves"] >= 250 and original["mapped"], "need a wet canopy")
    target = world / "horizon-mod-data/flow/shore.bin"
    with target.open("xb") as out:
        out.write(data)
    (player / "horizon-graphics.txt").write_text("lodDistance:0\nlodDiskCacheMiB:0\n")
    with instance(a, "canopy", PLAYERS[0]) as c:
        c.command("gamemode spectator @s")
        c.command("tp @s " + " ".join(map(str, EYE)))
        c.call("wait-for", "loaded", "--timeout", 55)
        c.command("weather clear 12000")
        c.command("time set noon")
        c.command("flowstyle smooth")
        c.command("flowstyle quality high")
        c.call("wait", 55)
        c.call("look-at", *TARGET)
        c.call("key", "f1", "tap")
        c.command("tick freeze")
        c.call("wait", 14)
        frozen = report["frozen"] = status(c)
        require(frozen["step"] >= original["step"] and frozen["shelves"] >= 250,
                "canopy missing after reload")
        for name, setting in (
            ("smooth", "effect optics true"),
            ("geometry", "effect optics false"),
            ("again", "effect optics true"),
            ("off", "off"),
        ):
            c.command("flowstyle " + setting)
            c.call("wait", 30)
            path = a.output / (name + ".png")
            c.call("screenshot", path)
            report[name] = metrics(path)
        end = status(c)
        require((end["step"], end["shelves"], end["stored"]) ==
                (frozen["step"], frozen["shelves"], frozen["stored"]),
                "water changed in the frozen comparison")
        c.command("tick unfreeze")
    report["saved"] = read(target.read_bytes())["step"]
    require(a.save.read_bytes() == data, "input changed")
    if a.baseline:
        ref = json.loads(a.baseline.read_text(encoding="utf8"))
        require(ref["ok"] and ref["input"] == report["input"] and ref["world"] == report["world"]
                and ref["build"]["horizon"] == report["build"]["horizon"]
                and ref["build"]["source"] != report["build"]["source"], "invalid comparison")
        for key in ("smooth", "again"):
            before, after = ref[key], report[key]
            require(hits(before) > 100, "baseline did not reproduce")
            require(hits(after) * 4 < hits(before), "bright cyan rim remains")
            require(after["bright_core"] * 2 > before["bright_core"] > 100,
                    "lost the bright falling water")
            report[key]["reference_pixels"] = hits(before)
        report["reference_build"] = ref["build"]
    report["ok"] = True


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    for key in ("client", "ctl", "resources", "output", "showcase", "save"):
        p.add_argument("--" + key, type=Path, required=True)
    p.add_argument("--baseline", type=Path)
    args = p.parse_args()
    args.output.mkdir()
    args.lan, args.render_distance, args.capture_size = True, 7, SIZE
    result = dict(eye=EYE, target=TARGET, size=SIZE, ok=False)
    try:
        run(args, result)
    finally:
        (args.output / "canopy.json").write_text(json.dumps(result, indent=2) + "\n")
        print({k: result.get(k) for k in ("smooth", "again", "off", "ok")})

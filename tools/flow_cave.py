"""Compare a generated cave waterfall in stock Horizon and standalone Flow.

Uses only fresh directories under a new output folder. Creates an ordinary
seed 42 Overworld in stock, closes it, then copies the stopped save. There
are no block edits or imported chunks. Keep homes, logs and save data local.
"""

import argparse
import hashlib
import json
import re
from pathlib import Path

from flow_basin import require
from flow_client_only import STOCK
from flow_loopback import PLAYERS
from flow_recovery import WORLD, clone, launch, receipt, snapshot
from flow_review import corners, feedback

# The two neighboring vertical runs occur across different chunk columns.
# Cut the survey through the falling water to challenge its open-edge check.
COLUMNS = ((49, 26), (39, 41))
BOX = (35, -11, 22, 53, 24, 45)
WINDOW = (45, -3, 22, 53, 17, 30)


def camera(c):
    c.command("gamemode spectator @s")
    c.command("tp @s 43.5 7.5 32.5 -136 6")
    c.call("wait", 30)
    c.call("wait-for", "loaded", "--timeout", 60)
    c.command("effect give @s night_vision 300 0 true")
    c.call("wait", 45)
    require(c.call("state")["player"]["block_pos"] == [43, 7, 32], "camera moved")


def census(c, report, name):
    cells = c.blocks(BOX)
    water = {p: s for p, s in cells.items() if s.split("[")[0] == "water"}
    falling = {p for p, s in water.items() if re.search(r"level=(8|9|1[0-5])\b", s)}
    runs = [sum((x, y, z) in falling for y in range(-7, 19)) for x, z in COLUMNS]
    air = {"air", "cave_air", "void_air"}
    exposed = sum(
        cells.get((x+dx, y, z+dz)) in air
        for x, y, z in falling if abs(x-43) <= 8 and abs(z-32) <= 8
        for dx, dz in ((1, 0), (0, 1), (-1, 0), (0, -1))
    )
    digest = hashlib.sha256(json.dumps(sorted(water.items())).encode()).hexdigest()
    report[name] = {
        "water_blocks": len(water),
        "falling": len(falling),
        "near_exposed_sides": exposed,
        "column_lengths": runs,
        "state_sha256": digest,
    }
    print(name, report[name], flush=True)
    require(runs == [26, 26], f"check generated falls in {name}")
    return water


def compare(c, folder, counts):
    """Same camera, unedited water. Leave the optics switch as we found it."""
    from flow_terrain import terrain

    c.call("key", "f1", "tap")
    try:
        for mode in ("smooth", "static", "realistic", "voxel", "restored"):
            if mode == "static":
                c.command("flowstyle effect optics false")
            else:
                c.command("flowstyle effect optics true")
                c.command("flowstyle " + ("smooth" if mode == "restored" else mode))
            c.call("wait", 12)
            counts[mode] = terrain(c)
            print(mode, counts[mode], flush=True)
            c.call("wait", 3)
            c.call("screenshot", folder / f"{mode}.png")
            if mode == "smooth":
                c.call("wait", 8)
                c.call("screenshot", folder / "smooth-later.png")
            require((counts[mode]["falling"] > 0) == (mode != "static"),
                    f"unexpected submitted falls in {mode}: {counts[mode]}")
    finally:
        c.command("flowstyle smooth")
        c.command("flowstyle effect optics true")
        c.call("key", "f1", "tap")


def run(args, report):
    report["build"] = receipt(args.client)
    require(not (args.stock.parent / "native-mods.json").exists(), "stock client required")
    with args.stock.open("rb") as stream:
        report["stock"] = hashlib.file_digest(stream, "sha256").hexdigest()
    require(report["stock"] == STOCK.get(report["build"]["horizon"]), "stock pairing")
    old, checked = args.output / "old", args.output / "checked"
    old.mkdir()
    with launch(args, "original", args.stock, old) as c:
        camera(c)
        c.call("wait", 280)
        expected = census(c, report, "original")
        c.call("screenshot", args.output / "original.png")
    original = old / PLAYERS[0] / "saves" / WORLD
    digest = snapshot(original)
    clone(original, checked)
    area = corners(WINDOW)

    def same(c, name):
        seen = census(c, report, name)
        altered = sum(seen.get(p) != expected.get(p) for p in seen.keys() | expected.keys())
        report[name]["changed"] = altered
        require(not altered, f"{name} changed {altered} water states")

    with launch(args, "review", args.client, checked) as c:
        camera(c)
        same(c, "before")
        report["preview"] = feedback(c, "preview " + area, "open edge")
        report["blocked"] = feedback(c, "adopt balanced", "Uncertain")
        same(c, "declined")
        report["kept"] = feedback(c, "keep", "normal Horizon")
        feedback(c, "region " + area, "protected")
        c.command("flow auto true")
        c.call("wait", 160)
        same(c, "automatic")
        if args.optics:
            report["views"] = {}
            compare(c, args.output, report["views"])
            same(c, "after_styles")
        c.call("screenshot", args.output / "automatic.png")
    with launch(args, "reopened", args.client, checked) as c:
        camera(c)
        report["saved"] = feedback(c, "kept 1", "Vanilla rules")
        feedback(c, "region " + area, "protected")
        c.call("wait", 200)
        same(c, "reloaded")
        c.call("screenshot", args.output / "reloaded.png")
    require(snapshot(original) == digest, "stock save changed")
    report["verified_original"] = True
    report["ok"] = True


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("client", "stock", "ctl", "resources", "output"):
        parser.add_argument("--" + key, required=True, type=lambda p: Path(p).resolve())
    parser.add_argument("--optics", action="store_true", help="compare falling faces on alpha.30 or newer")
    args = parser.parse_args()
    args.output.mkdir()
    report = {"seed": 42, "box": BOX, "window": WINDOW, "columns": COLUMNS, "ok": False}
    try:
        run(args, report)
    finally:
        (args.output / "result.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")


if __name__ == "__main__":
    main()

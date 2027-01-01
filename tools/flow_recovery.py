"""Exercise an upgrade, removal and rollback using only newly generated saves.

Supply trusted unmodified stock and two launcher-built native clients. The old
client writes a basin, a spring and two ordinary flowing water features. Only
stopped copies of that world are ever opened in another version.
"""

import argparse
import hashlib
import json
import shutil
from pathlib import Path
from types import SimpleNamespace

import flow_basin as basin
import flow_review as review
from flow_basin import require
from flow_loopback import PLAYERS, instance

WORLD = "Headwaters"


def launch(args, phase, executable, profile):
    options = SimpleNamespace(
        client=executable, ctl=args.ctl, resources=args.resources, lan=True, output=profile
    )
    print(phase, flush=True)
    return instance(options, phase, PLAYERS[0], world=WORLD, seed=42)


def receipt(executable):
    m = json.loads((executable.parent / "native-mods.json").read_bytes())
    require(
        not m.get("left_out")
        and not m.get("trial_build")
        and [x["id"] for x in m["mods"]] == ["flow"],
        "use a standalone native Flow client",
    )
    return {
        "horizon": m["horizon"],
        "flow": m["mods"][0]["version"],
        "source": m["mods"][0]["sha256"],
    }


def snapshot(folder):
    files = {
        f.relative_to(folder).as_posix(): hashlib.sha256(f.read_bytes()).hexdigest()
        for f in sorted(folder.rglob("*"))
        if f.is_file()
    }
    require("level.dat" in files, "missing world metadata")
    return hashlib.sha256(json.dumps(files, sort_keys=True).encode()).hexdigest()


def clone(folder, profile):
    destination = profile / PLAYERS[0] / "saves" / WORLD
    shutil.copytree(folder, destination)
    require(snapshot(destination) == snapshot(folder), "copy differs from stopped save")
    return destination


def fountain(c):
    cells = c.blocks(review.BUILD)
    require(cells.get((9, 217, 1)) == "sea_lantern", "missing fountain base")
    wet = {p: v for p, v in cells.items() if v.startswith("water")}
    require((8, 229, 0) in wet and (8, 218, 0) in wet, "fountain stopped")
    return cells


def check_basin(c, original):
    c.call("wait", 16)
    check = {"reclosed": original["reclosed"]}
    basin.check_spring(c, None, check)
    spring = check["spring"]
    require(
        spring["units"] == basin.INITIAL + spring["supplied"],
        "inherited basin is out of balance",
    )
    require(
        spring["supplied"] >= original["inflow"]["supplied"], "inherited counter reset"
    )
    return spring


def gated_stream(c):
    wet = c.blocks(review.FALL)
    require(any(v.startswith("water") for v in wet.values()), "no water in stream")
    require(wet.get((-13, 229, 0)) == "stone", "missing stream wall")
    return sum(v.startswith("water") for v in wet.values())


def run(args, report):
    report["old"] = receipt(args.old)
    report["new"] = receipt(args.new)
    require(report["old"]["source"] != report["new"]["source"], "same package")
    with args.stock.open("rb") as executable:
        report["stock_client_sha256"] = hashlib.file_digest(executable, "sha256").hexdigest()
    require(not (args.stock.parent / "native-mods.json").exists(), "use stock Horizon")
    old, candidate, removed, restored = (
        args.output / name for name in ("old", "upgrade", "removed", "restored")
    )
    old.mkdir()
    initial = report["initial"] = {}
    with launch(args, "create", args.old, old) as c:
        basin.run_test(c, None, initial)
        review.build(c)
        original = fountain(c)
        report["original_cells"] = gated_stream(c)
        basin.check_spring(c, None, initial)
    backup = old / PLAYERS[0] / "saves" / WORLD
    report["backup"] = snapshot(backup)
    upgraded = clone(backup, candidate)
    with launch(args, "upgrade", args.new, candidate) as c:
        report["upgraded"] = check_basin(c, initial)
        require(fountain(c) == original, "unmanaged fountain changed during upgrade")
        report["before_adoption"] = gated_stream(c)
        review.run(c, report.setdefault("adoption", {}), existing=True)
    with launch(args, "restart", args.new, candidate) as c:
        review.run(c, report.setdefault("release", {}), resume=True)
        require(fountain(c) == original, "protected fountain changed on restart")
        report["disabled"] = review.feedback(c, "disable", "Flow disabled")
        c.command("flowstyle off")
        c.call("wait", 60)
        report["disabled_cells"] = gated_stream(c)
    with launch(args, "enable", args.new, candidate) as c:
        review.feedback(c, "status", "Flow disabled")
        require(fountain(c) == original, "protected fountain changed while disabled")
        c.command("flow enable")
        c.call("wait", 24)
        start = c.status()
        c.call("wait", 80)
        end = c.status()
        require(
            end["springs"] == 1 and end["supplied"] > start["supplied"],
            "spring failed to restart",
        )
        require(
            end["units"] + end["sealed"] - start["units"] - start["sealed"]
            == end["supplied"] - start["supplied"] - end["returned"] + start["returned"],
            "restarted spring balance",
        )
        report["enabled"] = [start, end]
        review.feedback(c, "kept 1", "Vanilla rules")
        review.feedback(c, "disable", "Flow disabled")
        c.call("wait", 40)
    clone(upgraded, removed)
    with launch(args, "stock", args.stock, removed) as c:
        c.call("wait", 100)
        require(fountain(c) == original, "fountain changed after removal")
        report["stock_cells"] = gated_stream(c)
        gate = c.blocks()
        require(
            all(gate.get(p) == "bedrock" for p in basin.GATE),
            "damaged basin gate",
        )
    clone(backup, restored)
    with launch(args, "rollback", args.old, restored) as c:
        report["rolled_back"] = check_basin(c, initial)
        require(fountain(c) == original, "backup fountain changed")
        require(
            gated_stream(c) == report["original_cells"], "original fall did not return"
        )
    require(snapshot(backup) == report["backup"], "original save changed")
    report["ok"] = True


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for param in ("old", "new", "stock", "ctl", "resources", "output"):
        parser.add_argument("--" + param, type=lambda x: Path(x).resolve(), required=True)
    args = parser.parse_args()
    args.output.mkdir()
    report = {}
    with (args.output / "upgrade.json").open("x", encoding="utf8") as log:
        try:
            run(args, report)
        finally:
            print(json.dumps(report, indent=2), file=log)
    print("Upgrade, stream release, disable, enable, removal and rollback passed")


if __name__ == "__main__":
    main()

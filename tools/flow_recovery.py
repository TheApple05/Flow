"""Exercise an upgrade, removal and rollback using only newly generated saves.

Supply trusted unmodified stock and two launcher-built native clients. The old
client writes a basin, a spring and two ordinary flowing water features. Only
stopped copies of that world are ever opened in another version. The test uses
NumPy and nbtlib for its independent saved-water check.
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


def confirm_copy(c, profile, prompt, report):
    widgets = c.call("ui")["widgets"]
    if not any(w["id"] == "back-up-and-open" and w["enabled"] for w in widgets):
        return False
    rows = [w["label"] for w in widgets if w["kind"] == "row"]
    if len(rows) != 1 or rows[0] not in prompt:
        raise ValueError(f"unexpected world prompt: {rows}")
    c.call("screenshot", profile / "warning.png")
    report["warning"] = rows[0]
    c.call("click", "back-up-and-open")
    return True


def verify_backup(profile, original):
    from zipfile import ZipFile

    backups = list((profile / PLAYERS[0] / "backups").glob("*_Headwaters.zip"))
    require(len(backups) == 1, "missing or ambiguous game backup")
    expected = {
        f"{WORLD}/{p.relative_to(original).as_posix()}": p
        for p in original.rglob("*")
        if p.is_file() and p.relative_to(original).as_posix() != "session.lock"
    }
    with ZipFile(backups[0]) as z:
        require(sorted(z.namelist()) == sorted(expected), "backup file set")
        for name, p in expected.items():
            require(z.read(name) == p.read_bytes(), f"backup changed {name}")
    return len(expected)


def launch(args, phase, executable, profile, *, prompt=None, record=None):
    options = SimpleNamespace(
        client=executable,
        ctl=args.ctl,
        resources=args.resources,
        lan=True,
        output=profile,
    )

    def confirm(c):
        if confirm_copy(c, profile, prompt, record):
            return True
        # A stock build can enter the disabled save without a warning.
        # Only allow that for removal, on the byte-checked disposable copy.
        if phase == "stock" and c.call("state").get("player"):
            if c.call("ui")["screen"] == "playing":
                record["warning"] = None
                return True
        return False

    print(phase, flush=True)
    return instance(
        options,
        phase,
        PLAYERS[0],
        world=WORLD,
        seed=42,
        before_join=confirm if prompt else None,
    )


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


def saved_basin(folder):
    """Count actual water eighths in the stopped 26.4.1 save, across four chunks."""
    import io
    import struct
    import zlib
    from functools import lru_cache

    import nbtlib
    from flow_showcase import REGIONS, packed

    @lru_cache(maxsize=4)
    def states(cx, cz):
        path = folder / REGIONS / f"r.{cx // 32}.{cz // 32}.mca"
        with path.open("rb") as stream:
            stream.seek(4 * (32 * (cz % 32) + cx % 32))
            ref = int.from_bytes(stream.read(4), "big")
            require((ref >> 8) >= 2, "missing saved chunk")
            stream.seek(4096 * (ref >> 8))
            length, codec = struct.unpack(">IB", stream.read(5))
            require(codec == 2 and 1 < length <= (ref % 256) * 4096 - 4, "bad chunk")
            tag = nbtlib.File.parse(
                io.BytesIO(zlib.decompress(stream.read(length - 1)))
            )
        require((tag["xPos"], tag["zPos"]) == (cx, cz), "wrong saved chunk")
        return next(s["block_states"] for s in tag["sections"] if s["Y"] == 11)

    lo, floor, near, hi, top, far = basin.INTERIOR
    require(floor // 16 == top // 16 == 11, "basin section moved")
    water = {}
    for x in range(lo, hi + 1):
        for z in range(near, far + 1):
            st = states(x // 16, z // 16)
            palette = st["palette"]
            bits = max(4, (len(palette) - 1).bit_length())
            for y in range(floor, top + 1):
                off = (y % 16 * 16 + z % 16) * 16 + x % 16
                state = palette[
                    packed(st["data"], bits, off) if len(palette) > 1 else 0
                ]
                name = (
                    state.get("id", state.get("")) if isinstance(state, dict) else state
                )
                if name != "minecraft:water":
                    continue
                props = state.get("properties", {}) if isinstance(state, dict) else {}
                level = int(props.get("level", 0))
                require(0 <= level < 8, "unexpected falling water in saved basin")
                water[x, y, z] = 8 - level
    return {"units": sum(water.values()), "sides": basin.sides(water)}


def check_basin(c, original):
    c.call("wait", 16)
    check = {"reclosed": original["reclosed"]}
    basin.check_spring(c, None, check)
    spring = check["spring"]
    # 0.1.0-alpha.3 persists block levels and sources but has no basin.bin.
    # Check new inputs over the stopped world, including the final save ticks.
    require(
        spring["units"] + spring.get("sealed", 0) + spring["returned"]
        == original["saved"]["units"] + spring["supplied"],
        "inherited basin is out of balance",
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
        report["stock_client_sha256"] = hashlib.file_digest(
            executable, "sha256"
        ).hexdigest()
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
    require(
        report["old"]["flow"] == "0.1.0-alpha.3"
        and not (backup / "horizon-mod-data/flow/basin.bin").exists(),
        "expected the legacy water format",
    )
    saved = initial["saved"] = saved_basin(backup)
    require(
        saved["units"] >= initial["spring"]["units"]
        and saved["sides"][1] == initial["spring"]["right"],
        "old save lost water or leaked through the gate",
    )
    upgraded = clone(backup, candidate)
    version = report["new"]["flow"]
    upgrade = report["upgrade_prompt"] = {}
    with launch(
        args,
        "upgrade",
        args.new,
        candidate,
        prompt={f"flow, saved with 0.1.0-alpha.3, now {version}"},
        record=upgrade,
    ) as c:
        upgrade["verified_files"] = verify_backup(candidate, backup)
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
            == end["supplied"]
            - start["supplied"]
            - end["returned"]
            + start["returned"],
            "restarted spring balance",
        )
        report["enabled"] = [start, end]
        review.feedback(c, "kept 1", "Vanilla rules")
        review.feedback(c, "disable", "Flow disabled")
        c.call("wait", 40)
    closed = snapshot(upgraded)
    clone(upgraded, removed)
    removal = report["removal_prompt"] = {"disabled_save": closed}
    with launch(
        args,
        "stock",
        args.stock,
        removed,
        prompt={f"flow, version {version} (code mod)", f"flow, version {version}"},
        record=removal,
    ) as c:
        if removal["warning"] is not None:
            removal["verified_files"] = verify_backup(removed, upgraded)
        else:
            removal["verified_files"] = 0
            require(
                not list((removed / PLAYERS[0] / "backups").glob("*_Headwaters.zip")),
                "unexpected automatic backup, inspect before reporting removal",
            )
        c.call("wait", 100)
        require(fountain(c) == original, "fountain changed after removal")
        report["stock_cells"] = gated_stream(c)
        gate = c.blocks()
        require(
            all(gate.get(p) == "bedrock" for p in basin.GATE),
            "damaged basin gate",
        )
    require(snapshot(upgraded) == closed, "disabled backup changed")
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
        parser.add_argument(
            "--" + param, type=lambda x: Path(x).resolve(), required=True
        )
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

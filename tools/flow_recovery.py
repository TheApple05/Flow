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
import struct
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


def saved_inputs(path, version, blocks):
    """Read the stopped tank's counters independently of both running clients."""
    if version == "0.1.0-alpha.3":
        require(not path.exists(), "unexpected basin in the legacy format")
        return {"supplied": 0, "returned": 0}
    # Both public builds write FBW1/FBR2 for this one loaded tank with
    # weather exchange off. Reject other layouts even on a recognised build.
    require(
        version in ("0.2.0-alpha.1", "0.2.0-alpha.50"),
        "no decoder for this starting version",
    )
    data = path.read_bytes()
    magic, size = struct.unpack_from("<4sI", data)
    require(magic == b"FBW\x01" and size == len(data) - 8, "expected a single saved basin")
    header = struct.Struct("<4s6i6QhB")
    tag, *values = header.unpack_from(data, 8)
    require(tag == b"FBR\x02" and tuple(values[:6]) == basin.INTERIOR, "wrong saved tank")
    supplied, returned = values[10:12]
    require(not values[-1], "expected a loaded tank at shutdown")
    # A tank cell stores current level, distant baseline and held eighths.
    # Check the ledger against the independent region files on both sides.
    x0, y0, z0, x1, y1, z1 = basin.INTERIOR
    cell = struct.Struct("<BBI")
    offset = 8 + header.size
    water = {}
    for x in range(x0, x1 + 1):
        for z in range(z0, z1 + 1):
            for y in range(y0, y1 + 1):
                level, base, held = cell.unpack_from(data, offset)
                offset += cell.size
                require(level <= 9 and not base and not held, "unexpected water in storage")
                if 0 < level < 9:
                    water[x, y, z] = level
    require(data[offset:] == b"\0\0", "unexpected apertures in closed tank")
    require(
        sum(water.values()) == blocks["units"] and basin.sides(water) == blocks["sides"],
        "saved maps disagree across the gate",
    )
    require(basin.INITIAL + supplied == blocks["units"] + returned, "old spring balance")
    return {"supplied": supplied, "returned": returned}


def check_basin(c, original):
    c.call("wait", 16)
    check = {"reclosed": original["reclosed"]}
    basin.check_spring(c, None, check)
    spring = check["spring"]
    # Earlier builds may already have counted the spring's final save ticks.
    old = original["saved"]["counters"]
    added = spring["supplied"] - old["supplied"]
    lost = spring["returned"] - old["returned"]
    require(added > 0 and lost >= 0, "spring counters stopped or reset")
    require(
        spring["units"] + spring.get("sealed", 0) + lost == original["saved"]["units"] + added,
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
    old_version = report["old"]["flow"]
    saved = initial["saved"] = saved_basin(backup)
    saved["counters"] = saved_inputs(
        backup / "horizon-mod-data/flow/basin.bin", old_version, saved
    )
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
        prompt={f"flow, saved with {old_version}, now {version}"},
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


def displaced(args, report, connected):
    """Restore a full, sealed displacement and remove Flow on a stopped copy."""
    stock = args.recover_to_stock
    require(not (stock.parent / "native-mods.json").exists(), "use stock Horizon")
    # Use the exported 26.4.1 game content for both runs. A directory copied
    # into a launcher installation has no runtime registration of its own.
    exported = args.resources / "horizon-resources.json"
    stock_copy = stock.parent / ".local/horizon-client/26.4.1/horizon-resources.json"
    require(
        exported.read_bytes() == stock_copy.read_bytes(),
        "the export does not match the prepared stock game",
    )
    report["game_manifest_sha256"] = hashlib.sha256(exported.read_bytes()).hexdigest()
    with stock.open("rb") as executable:
        report["stock_client_sha256"] = hashlib.file_digest(
            executable, "sha256"
        ).hexdigest()

    def copy_world(src, name, *, remove=False):
        profile = SimpleNamespace(**vars(args))
        profile.output = args.output / name
        dest = profile.output / "session"
        dest.mkdir(parents=True)
        for file in ("server.properties", "ops.json", "whitelist.json", "eula.txt"):
            shutil.copyfile(template / file, dest / file)
        shutil.copytree(src, dest / "world")
        require(snapshot(dest / "world") == snapshot(src), "save copy differs")
        if remove:
            # The stock Horizon client executable includes the dedicated
            # engine. Give it and the players only the stock resources.
            profile.client = profile.server = stock
            profile.server_resources = profile.resources
        return profile

    sealed = {12, 19}
    full = sealed | {15}
    released = sealed | {16}

    def visit(host, guest):
        for c in (host, guest):
            c.command("gamemode spectator @s")
            c.command("tp @s 15.5 182 5.5")
            c.call("wait", 15)
            c.call("wait-for", "loaded", "--timeout", 45)

    def check(name, host, guest, expected, held, *, stock=False):
        host.call("wait", 20)
        row = report.setdefault("readings", {})[name] = {}
        for label, c in (("host", host), ("guest", guest)):
            wet = basin.volume(c.blocks((11, 179, 0, 20, 179, 0)))
            row[label] = sorted([x, v] for (x, _, _), v in wet.items())
            require(
                wet == {(x, 179, 0): 8 for x in expected},
                f"{label} saw {wet} at {name}",
            )
        if not stock:
            line = row["status"] = review.feedback(host, "status", "reserve=")
            fields = dict(item.split("=", 1) for item in line.split() if "=" in item)
            require(fields["fault"] == "false" and fields["skipped"] == "0", line)
            row["held"] = int(fields["reserve"])
            require(row["held"] == held, line)
            require(
                sum(wet.values()) + row["held"] == 24, "missing or duplicated transfer"
            )
            row["protected"] = review.feedback(guest, "owner 12 179 0", "Horizon")

    template = args.output / "session"
    origin = template / "world"
    with instance(args, "fill", "server"), connected(args, "fill") as (host, guest):
        visit(host, guest)
        # A sealed source predates conversion. The other two become finite.
        host.command("fill 11 177 -1 20 180 1 stone")
        host.command("setblock 12 179 0 water")
        review.feedback(host, "auto true", "auto=true")
        for x in (15, 19):
            host.command(f"setblock {x} 179 0 water")
        check("full", host, guest, full, 0)
        review.feedback(guest, "owner 15 179 0", "Flow finite water")
        host.command("setblock 15 179 0 stone")
        check("sealed", host, guest, sealed, 8)
    report["backup"] = snapshot(origin)
    # Decode the stopped ownership file independently of the in-game report.
    data = (origin / "horizon-mod-data/flow/displaced.bin").read_bytes()
    version, count, length = struct.unpack_from("<BII", data)
    require(
        (version, count, length) == (2, 1, 14) and len(data) == 36,
        "unexpected held file",
    )
    owner = report["owned_cell"] = struct.unpack_from("<iiiB", data, 9)
    credit = report["held_cell"] = struct.unpack_from("<iiiB", data, 23)
    require(
        owner == (19, 179, 0, 8) and data[22] == 1 and credit == (15, 179, 0, 8),
        "wrong saved transfer",
    )
    restored = copy_world(origin, "restored")
    with (
        instance(restored, "load", "server"),
        connected(restored, "load") as (host, guest),
    ):
        visit(host, guest)
        check("restored", host, guest, sealed, 8)
        review.feedback(guest, "owner 19 179 0", "Flow finite water")
        # The only free cell is on the other side of the chunk boundary.
        host.command("setblock 16 179 0 air")
        host.command("flow wake 15 179 0")
        check("returned", host, guest, released, 0)
        review.feedback(guest, "owner 16 179 0", "Flow finite water")
        review.feedback(host, "disable", "auto=false")
        check("disabled", host, guest, released, 0)
        review.feedback(guest, "owner 16 179 0", "Horizon")
        review.feedback(host, "enable", "auto=true")
        check("reenabled", host, guest, released, 0)
        review.feedback(guest, "owner 16 179 0", "Horizon")
        review.feedback(host, "disable", "auto=false")

    closed = restored.output / "session/world"
    report["disabled"] = snapshot(closed)
    require(
        (closed / "horizon-mod-data/flow/displaced.bin").read_bytes() == b"\x01",
        "unexpected remaining ownership or held water",
    )
    removed = copy_world(closed, "removed", remove=True)
    with (
        instance(removed, "stock", "server"),
        connected(removed, "stock") as (host, guest),
    ):
        visit(host, guest)
        check("stock", host, guest, released, 0, stock=True)
        for c in (host, guest):
            require(
                c.blocks((16, 178, 0, 16, 178, 0)).get((16, 178, 0)) == "stone",
                "stock save lost the floor",
            )
        host.command("setblock 16 178 0 air")
        host.call("wait", 40)
        for label, c in (("host", host), ("guest", guest)):
            column = c.blocks((16, 178, 0, 16, 179, 0))
            report[label + "_drop"] = [column.get((16, y, 0), "") for y in (179, 178)]
            top, below = report[label + "_drop"]
            require(
                basin.volume({(16, 179, 0): top}) == {(16, 179, 0): 8}
                and below.split("[")[0] == "water",
                f"no ordinary flow for {label}: {column}",
            )
    require(
        snapshot(closed) == report["disabled"] and snapshot(origin) == report["backup"],
        "operation wrote to a stopped backup",
    )
    print(
        "Two-player displacement, backup restore and stock server removal passed",
        flush=True,
    )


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

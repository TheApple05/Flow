"""Exercise the separate showcase zip on a disposable loopback server."""

import hashlib
import re
import zipfile
from pathlib import Path

import flow_cove_run as run
from flow_basin import require, volume
from flow_cove_sites import DAM, TANK
from flow_review import feedback
from flow_showcase import FILES, World


def install(source: Path, world: Path):
    require(not world.exists(), "the target world must be new")
    with zipfile.ZipFile(source) as archive:
        names = {"CascadeCove/" + p for p in FILES}
        require(
            set(archive.namelist()) == names and len(archive.infolist()) == len(names),
            "unexpected world contents",
        )
        require(
            sum(f.file_size for f in archive.infolist()) < 128 * 1024 * 1024,
            "unexpected world size",
        )
        for name in sorted(FILES):
            dest = world / name
            dest.parent.mkdir(parents=True, exist_ok=True)
            with dest.open("xb") as stream:
                stream.write(archive.read("CascadeCove/" + name))
    World(world)
    return hashlib.sha256(source.read_bytes()).hexdigest()


def visit(players, site, ticks=22):
    for p in players:
        p.command("flow show " + site)
    for p in players:
        p.call("wait", ticks)
        p.call("wait-for", "loaded", "--timeout", 45)


def read_state(c):
    row = feedback(c, "status", "units=")
    values = {key: int(n) for key, n in re.findall(r"\b(\w+)=(-?\d+)", row)}
    return dict(values, remote="Flow distant" in row)


def resumed(c, g, report):
    visit((c, g), "lab", 30)
    server = c.status()
    require(server["units"] == 800, "resumed lab mass")
    require(
        all(sum(volume(p.blocks(TANK)).values()) == 800 for p in (c, g)),
        "client lab mass after reconnect",
    )
    report["lab"] = server
    visit((g, c), "dam", 30)
    require(
        all(sum(volume(p.blocks(DAM)).values()) == 4488 for p in (c, g)),
        "client dam mass after reconnect",
    )
    report["gauge"] = feedback(c, "sample -105 65 18", "Flow gauge")
    report["dam_live"] = "loaded=true" in report["gauge"]
    require(report["dam_live"], "missing dam instance after rejoin")
    visit((c, g), "cove", 26)
    report["shore"] = run.status(c)


def authority(c, g):
    """Confirm that a visitor can change their appearance but cannot stop a feed.

    Only the disposable server copy has its second test operator demoted.
    Verify a positive control on the same client after the role is restored.
    """
    before = run.status(c)
    require(before["feed"] > 0, "an active supply is required")
    require(g.call("state")["gamemode"] == "spectator", "visitor must be at the cove")
    c.command("deop flowguest")
    try:
        g.call("wait", 14)
        g.command("gamemode creative @s")
        g.command("flow dryfall")
        g.call("wait", 28)
        visitor = run.status(c)
        require(
            g.call("state")["gamemode"] == "spectator",
            "test operator retained commands",
        )
        require(visitor["feed"] > before["feed"], "visitor stopped the fall")
        g.command("flowmenu")
        g.call("wait", 7)
        g.call("click-button", "Water settings")
        g.call("wait", 6)
        g.call("click-button", "Voxel")
        g.call("wait", 7)
        labels = [b["label"] for b in g.call("screen")["buttons"]]
        require("[ Voxel ]" in labels, "visitor unable to change local optics")
        g.call("click-button", "Smooth")
        g.call("wait", 6)
        g.call("click-button", "Done")
        g.call("wait", 8)
    finally:
        c.command("op flowguest")
    g.call("wait", 16)
    g.command("flow dryfall")
    g.call("wait", 12)
    off = run.status(c)
    g.call("wait", 28)
    stopped = run.status(c)
    require(
        stopped["step"] > off["step"] and stopped["feed"] == off["feed"],
        "no control after operator restoration",
    )
    g.command("flow fall 0 175 -11")
    g.call("wait", 22)
    resumed = run.status(c)
    require(resumed["feed"] > stopped["feed"], "supply did not resume")
    return {
        "observer": "spectator",
        "local_style": "voxel",
        "supplied_units": [
            row["feed"] for row in (before, visitor, off, stopped, resumed)
        ],
        "steps": [row["step"] for row in (before, visitor, off, stopped, resumed)],
    }


def exercise(args, report, instance, connected):
    report["world_sha256"] = install(args.showcase, args.output / "session/world")
    with instance(args, "cove", "server"):
        with connected(args, "visit") as (c, g):
            c.call("wait", 64)
            report["host"] = run.status(c)
            report["guest"] = run.status(g)
            require(
                report["guest"]["step"] >= report["host"]["step"],
                "server clock moved backwards",
            )
            report["gates"] = run.gates(c, g)
            visit((g, c), "dam", 50)
            prior = read_state(c)
            # Natural unload time is engine-dependent. Measure it, never assume
            # a teleport or a rejoin alone proves that a chunk was released.
            c.call("wait", 385)
            later = read_state(g)
            report["away"] = {
                "start": prior,
                "later": later,
                "distant": later.get("far", 0) > 0,
            }
            require(
                later["units"] == 800 and later["steps"] > prior["steps"],
                "lab stopped or changed total while away",
            )
            print("Two gate sites and distant observations", report["away"], flush=True)
        with connected(args, "return") as (c, g):
            resumed(c, g, report.setdefault("rejoined", {}))
    with instance(args, "disk", "server"), connected(args, "reload") as (c, g):
        resumed(c, g, report.setdefault("restarted", {}))
        require(
            report["restarted"]["shore"]["step"] >= report["rejoined"]["shore"]["step"],
            "lost shoreline state on restart",
        )
        require(
            report["restarted"]["lab"]["steps"] >= later["steps"],
            "lost basin state on restart",
        )
        report["distant_verified"] = bool(
            report["away"]["distant"] and report["restarted"]["lab"]["reunions"] > 0
        )
        if args.permissions:
            report["permissions"] = authority(c, g)
        print(
            "Paired restart passed. Distant steps observed",
            report["distant_verified"],
            flush=True,
        )

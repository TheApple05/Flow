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
        print(
            "Paired restart passed. Distant steps observed",
            report["distant_verified"],
            flush=True,
        )

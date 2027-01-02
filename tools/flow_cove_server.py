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
from flow_water_check import read as read_shore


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


def resumed(c, g, report, *, dam_boat=False):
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
    if dam_boat:
        from flow_boats import dam_pose

        report["dam_boat"] = dam_pose(g)
    visit((c, g), "cove", 26)
    report["shore"] = run.status(c)


def graph(c):
    """Query the client's own counters without starting a recording."""
    marker = c.call("events", "--limit", 1)["last"]
    c.command("flowstyle graph")
    c.call("wait-for", "chat", "Flow graph samples=", "--since", marker, "--timeout", 8)
    line = next(
        event["text"]
        for event in c.call("events", "--since", marker)["events"]
        if event["event"] == "chat" and "Flow graph samples=" in event["text"]
    )
    data = dict(re.findall(r"(\w+)=([\w.]+)", line))
    return {k: None if v == "unavailable" else float(v) for k, v in data.items()}


def authority(c, g, check_graphs=False, check_panel=False):
    """Confirm that a visitor can change their appearance but cannot stop a feed.

    Only the disposable server copy has its second test operator demoted.
    Verify a positive control on the same client after the role is restored.
    """
    before = run.status(c)
    require(before["feed"] > 0, "an active supply is required")
    require(g.call("state")["gamemode"] == "spectator", "visitor must be at the cove")
    samples = {}
    panel = {}
    if check_panel:
        from flow_forcing import controls

        panel["before"] = controls(c, "physics")["gravity"]
        require(panel["before"] == "100", "requires default gravity")
        panel["read"] = feedback(g, "panel 51", "Shore controls loaded")
    if check_graphs:
        feedback(c, "graph true", "Recording Flow server timing")
        c.call("wait", 16)
        samples["host"] = graph(c)
        samples["private"] = graph(g)
        require(samples["host"]["samples"] > 0, "host received no timings")
        require(samples["private"]["samples"] == 0, "observer got another client's trace")
        feedback(g, "graph true", "Recording Flow server timing")
        g.call("wait", 20)
        samples["before"] = graph(g)
        require(samples["before"]["samples"] > 0, "operator got no data")
    c.command("deop flowguest")
    try:
        g.call("wait", 14)
        if check_graphs:
            samples["revoked"] = graph(g)
            g.command("flow graph true")
        g.command("gamemode creative @s")
        g.command("flow dryfall")
        if check_panel:
            g.command("flow adjust 52 -16 63 -12 gravity 100 110")
        g.call("wait", 28)
        visitor = run.status(c)
        if check_panel:
            panel["denied"] = controls(c, "physics")["gravity"]
            require(panel["denied"] == "100", "visitor changed gravity")
        if check_graphs:
            samples["denied"] = graph(g)
            require(samples["denied"] == samples["revoked"], "timings after demotion")
            samples["continued"] = graph(c)
            require(
                samples["continued"]["samples"] > samples["host"]["samples"],
                "another observer's graph stalled",
            )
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
    if check_panel:
        adjust = "adjust {} -16 63 -12 gravity {} {}"
        try:
            feedback(g, adjust.format(53, 100, 110), "Shore change saved")
            panel["allowed"] = controls(c, "physics")["gravity"]
            require(panel["allowed"] == "110", "operator edit failed")
            feedback(g, adjust.format(54, 100, 105), "Refreshed without saving")
            feedback(g, "adjust 55 0 63 0 gravity 110 101", "Refreshed without saving")
            feedback(g, adjust.format(56, 110, 151), "Invalid panel value")
            require(controls(c, "physics")["gravity"] == "110", "bad adjustment saved")
        finally:
            panel["restored"] = controls(c, "tune gravity 100")["gravity"]
        require(panel["restored"] == "100", "gravity restore failed")
    if check_graphs:
        feedback(g, "graph true", "Recording Flow server timing")
        g.call("wait", 12)
        samples["restored"] = graph(g)
        g.call("wait", 16)
        samples["restarted"] = graph(g)
        require(
            samples["restarted"]["samples"] > samples["restored"]["samples"],
            "no fresh recording after restoring permissions",
        )
        for observer in [c, g]:
            feedback(observer, "graph false", "Flow server sample stopped")
            observer.call("wait", 8)
            require(graph(observer)["left"] == 0, "server trace did not stop")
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
        **({"graphs": samples} if check_graphs else {}),
        **({"panel": panel} if check_panel else {}),
        "observer": "spectator",
        "local_style": "voxel",
        "supplied_units": [
            row["feed"] for row in (before, visitor, off, stopped, resumed)
        ],
        "steps": [row["step"] for row in (before, visitor, off, stopped, resumed)],
    }


# The generator leaves these 198 cells empty. At full width the tray
# holds 63 blocks. The rim keeps its supply separate from the sea.
TRAY = (-5, 125, -10, 5, 126, -2)
INTERIOR = (-4, 126, -9, 4, 126, -3)


def tray(players, expected):
    for c in players:
        cells = c.blocks(TRAY)
        require(
            len(cells) == expected and set(cells.values()) <= {"stone"},
            "unexpected blocks at the waterfall",
        )


def hold_water(c, g, out):
    c.command("gamemode spectator @s")
    tray((c, g), 0)
    for action in (
        "tide false",
        "waves 0",
        "shoreeffect rain false",
        "shoreeffect evaporation false",
    ):
        c.command("flow " + action)
    c.command("fill -5 125 -10 5 125 -2 stone keep")
    for edge in [
        "-5 126 -10 5 126 -10",
        "-5 126 -2 5 126 -2",
        "-5 126 -9 -5 126 -3",
        "5 126 -9 5 126 -3",
    ]:
        c.command("fill " + edge + " stone keep")
    c.call("wait", 50)
    tray((c, g), 135)
    g.command("flow dryfall")
    g.call("wait", 160)
    a, b = out["settled"] = [run.status(p) for p in (c, g)]
    require(a["stored"] == b["stored"] and a["feed"] == b["feed"], "open boundary")
    # Perched counts the whole cliff, including other wet ledges.
    # Only this sealed volume must stay fixed across ticks and restarts.
    here, there = out["selected"] = [run.shelf_volume(p, INTERIOR) for p in (c, g)]
    require(here == there and here["units"] > 4096, "empty or leaking tray")
    require(here["units"] == here["fresh"], "seawater in a spring-fed tray")
    require(min(a["perched"], b["perched"]) >= here["units"], "bad ledge total")
    out["gauges"] = [feedback(p, "sample 0 126 -6", "Flow gauge") for p in (c, g)]
    require(
        all("surface=126." in s and "loaded=true" in s for s in out["gauges"]),
        "high gauge",
    )
    out["below"] = feedback(c, "sample 0 63 -6", "Flow gauge")
    require("surface=126." not in out["below"], "lower water moved to shelf")


def check_tray(c, g, out):
    tray((c, g), 135)
    before = out["settled"][0]
    for reading in (out["disk"], run.status(c), run.status(g)):
        for k in ("feed", "stored", "in", "out", "edits", "rain", "evap"):
            require(reading[k] == before[k], "changed sealed " + k)
    restored = out["restored"] = [run.shelf_volume(p, INTERIOR) for p in (c, g)]
    for reading in [out["disk"]["selected"], *restored]:
        require(reading == out["selected"][0], "tray changed on disk or reload")
    g.command("fill -5 125 -10 5 126 -2 air replace stone")
    c.call("wait", 135)
    tray((c, g), 0)
    out["released"] = [run.status(p) for p in (c, g)]
    out["drained"] = [run.shelf_volume(p, INTERIOR) for p in (c, g)]
    for r, box in zip(out["released"], out["drained"], strict=True):
        require(r["stored"] == before["stored"], "lost shelf water")
        require(box == {"cells": 0, "units": 0, "fresh": 0}, "water above removed tray")
    for action in ("tide true", "waves 100", "shoreeffect rain true", "fall 0 175 -11"):
        c.command("flow " + action)
    c.call("wait", 20)
    require(run.status(c)["feed"] > before["feed"], "feed did not restart")


def exercise(args, report, instance, connected):
    report["world_sha256"] = install(args.showcase, args.output / "session/world")
    dam_boat = getattr(args, "dam_boat", False)
    with instance(args, "cove", "server"):
        with connected(args, "visit") as (c, g):
            c.call("wait", 64)
            report["host"] = run.status(c)
            report["guest"] = run.status(g)
            require(
                report["guest"]["step"] >= report["host"]["step"],
                "server clock moved backwards",
            )
            track = None
            if dam_boat:
                from flow_boats import dam_travel, observe_dam

                poses = report["dam_boat"] = []
                track = observe_dam(c, g, args.output, poses)
            report["gates"] = run.gates(c, g, observe_dam=track)
            if dam_boat:
                report["dam_travel"] = dam_travel(poses)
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
            resumed(c, g, report.setdefault("rejoined", {}), dam_boat=dam_boat)
            if "shelves" in report["host"]:
                hold_water(c, g, report.setdefault("tray", {}))
    if "tray" in report:
        path = args.output / "session/world/horizon-mod-data/flow/shore.bin"
        report["tray"]["disk"] = read_shore(path.read_bytes(), shelf=INTERIOR)
    with instance(args, "disk", "server"), connected(args, "reload") as (c, g):
        resumed(c, g, report.setdefault("restarted", {}), dam_boat=dam_boat)
        if "tray" in report:
            check_tray(c, g, report["tray"])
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
            report["permissions"] = authority(
                c, g, getattr(args, "graphs", False), getattr(args, "panel", False)
            )
        if dam_boat:
            travel = report["dam_travel"]
            require(travel["downstream_blocks"] > 0.15, "boat did not drift downstream")
            require(travel["heading_change_degrees"] > 0.3, "no measurable turn at the dam")
            for camera in ("near", "far"):
                shut, flow, drained = (poses[k][camera] for k in (0, 1, 4))
                require(shut.get("spill_faces") == 0, f"{camera}: spill before opening")
                require(
                    0 < flow.get("spill_faces", 0) <= flow["falling"] == flow["fall_faces"],
                    f"{camera}: open gate failed to submit its falling faces: {flow}",
                )
                require(
                    drained.get("spill_faces") == 0,
                    f"{camera}: check for a lingering spill after closure: {drained}",
                )
        print(
            "Paired restart passed. Distant steps observed",
            report["distant_verified"],
            flush=True,
        )

"""Walk the guide and nine views of a running disposable Cascade Cove.

Use an operator in an isolated world. The visit changes the local style and
player position. It does not touch either gate. The optional camera check
records positions from the running client, not generated keyframes.
"""

import argparse
import json
from pathlib import Path

from flow_basin import Client, require
from flow_cove_run import status
from flow_cove_sites import SITE_VIEWS


def labels(c):
    c.call("wait", 6)
    return [b["label"] for b in c.call("screen")["buttons"]]


def select(c, label):
    current = labels(c)
    require(label in current, f"expected {label} on page {current}")
    c.call("click-button", label)


def edit_shore(c, snap):
    """Change one field on the test shore, race another edit and restore it."""
    from flow_forcing import controls

    def gravity():
        return int(controls(c, "physics")["gravity"])

    original = gravity()
    require(original == 100, "requires default gravity")
    report = {"before": original}
    select(c, "Physics")
    c.call("wait", 15)
    try:
        select(c, "Next control")
        select(c, "+10")
        report["draft"] = gravity()
        require(report["draft"] == original, "draft changed water")
        snap("draft")
        select(c, "Apply")
        c.call("wait", 15)
        report["applied"] = gravity()
        require(report["applied"] == 110, "did not apply gravity")
        snap("applied")
        select(c, "+1")
        controls(c, "tune gravity 102")
        select(c, "Apply")
        c.call("wait", 15)
        report["conflict"] = gravity()
        require(report["conflict"] == 102, "stale draft won")
        snap("conflict")
        select(c, "−1")
        select(c, "−1")
        select(c, "Apply")
        c.call("wait", 15)
        report["restored"] = gravity()
        require(report["restored"] == original, "fresh edit after conflict failed")
        select(c, "Previous")
        select(c, "−100")
        select(c, "Reload")
        c.call("wait", 15)
        require(controls(c, "physics")["discharge"] == "885", "reload saved a draft")
        snap("reloaded")
        select(c, "Back")
    finally:
        if gravity() != original:
            controls(c, f"tune gravity {original}")
    return report


def guide(c, record, shots, physics=False):
    def snap(name):
        if shots:
            c.call("screenshot", shots / (name + ".png"))

    report = record["guide"] = {}
    c.command("flowmenu")
    c.call("wait", 8)
    report["home"] = labels(c)
    snap("home")
    select(c, "Water settings")
    report["initial"] = labels(c)
    snap("appearance")
    for choice in (
        "Realistic",
        "Voxel",
        "Smooth",
        "Potato",
        "Low",
        "Balanced",
        "High",
        "Cinematic",
        "Auto",
    ):
        if f"[ {choice} ]" not in labels(c):
            select(c, choice)
        require(f"[ {choice} ]" in labels(c), "selection failed: " + choice)
    report["final"] = labels(c)
    select(c, "Details")
    report["effects"] = labels(c)
    snap("optics")
    if "More details" in report["effects"]:
        select(c, "More details")
        detail = report["water_and_air"] = labels(c)
        snap("contact")
        before, after = "Optics  On", "Optics  Off"
        if after in detail:
            before, after = after, before
        select(c, before)
        try:
            changed = report["toggled"] = labels(c)
            require(after in changed and before not in changed, "optics toggle failed")
            require(
                [s for s in changed if s != after] == [s for s in detail if s != before],
                "unrelated water settings changed",
            )
        finally:
            if after in labels(c):
                select(c, after)
        require(labels(c) == detail, "original effects were not restored")
        select(c, "Back")
    select(c, "Sound")
    report["sound"] = labels(c)
    snap("sound")
    select(c, "Cove")
    select(c, "Experiment")
    report["experiment"] = labels(c)
    snap("laboratory")
    select(c, "Weather & light")
    report["sky"] = labels(c)
    select(c, "Cove")
    select(c, "Developer")
    report["developer"] = labels(c)
    snap("developer")
    if "Next graph" in report["developer"]:
        # A held chart is a local copy. Keep sampling the live world while the
        # player flips through that copy, then verify that the solver ran.
        select(c, "Hold graphs")
        report["held"] = labels(c)
        require("Resume graphs" in report["held"], "hold did not latch")
        before = status(c)["step"]
        for trace in ("cells", "parcels", "payload", "interval", "storage", "frames"):
            select(c, "Next graph")
            require("Resume graphs" in labels(c), "chart selection lost hold")
            snap("held-" + trace)
        after = status(c)["step"]
        report["held_steps"] = [before, after]
        require(after > before, "holding charts stopped the world")
        select(c, "Resume graphs")
        require("Hold graphs" in labels(c), "chart did not return to live data")
        snap("resumed")
        if "Server" in report["developer"]:
            select(c, "Server")
            select(c, "Start sample")
            c.call("wait", 32)
            report["server"] = labels(c)
            require("New sample" in report["server"], "no server timings")
            snap("host-ticks")
            select(c, "Flow work")
            require("Host ticks" in labels(c), "Flow timing graph missing")
            snap("simulation")
            select(c, "Stop sample")
            if physics:
                report["physics"] = edit_shore(c, snap)
            select(c, "Client")
    select(c, "Cove")
    select(c, "Travel")
    report["locations"] = labels(c)
    snap("map")
    select(c, "Cascade Cove")
    c.call("wait", 16)
    require(c.call("state")["gamemode"] == "spectator", "guide did not switch camera")


def visit(c, record, shots):
    results = record["views"] = {}
    buttons = record.get("guide", {}).get("locations")
    for i, (name, (pos, _)) in enumerate(SITE_VIEWS.items()):
        if buttons:
            c.command("flowmenu")
            select(c, "Travel")
            select(c, buttons[i])
        else:
            c.command("flow show " + name)
        c.call("wait", 15)
        c.call("wait-for", "loaded", "--timeout", 45)
        state = c.call("state")
        actual = state["player"]["block_pos"]
        require(state["gamemode"] == "spectator", f"expected spectator for {name}")
        require(
            sum((a - b) ** 2 for a, b in zip(actual, pos)) <= 1,
            f"{name} missed {pos} at {actual}",
        )
        results[name] = actual
        if shots:
            c.call("screenshot", shots / (name + ".png"))
        print(name, actual, flush=True)
    c.command("flow show explore")
    c.call("wait", 20)
    c.call("wait-for", "loaded", "--timeout", 45)
    require(c.call("state")["gamemode"] == "creative", "explore failed")
    record["after_visit"] = status(c)


def playback(c, record):
    start = c.call("state")
    for mode, ticks in (("cinematic", 832), ("benchmark", 384)):
        row = record[mode] = {
            "start": start["player"]["block_pos"],
            "duration_ticks": ticks,
        }
        points = row["observed"] = []
        c.command("flow show " + mode)
        for _ in range(6):
            c.call("wait", ticks // 8)
            state = c.call("state")
            require(state["gamemode"] == "spectator", "unexpected early exit")
            points.append(state["player"]["block_pos"])
        require(len({tuple(p) for p in points}) >= 5, "camera stalled")
        c.call("wait", ticks // 4 + 25)
        end = c.call("state")
        row["end"] = end["player"]["block_pos"]
        require(
            end["gamemode"] == start["gamemode"] and row["start"] == row["end"],
            "tour did not restore player",
        )
        print(mode, points, flush=True)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--ctl", required=True)
    p.add_argument("--socket", required=True)
    p.add_argument("--out", required=True, type=Path)
    p.add_argument("--guide", action="store_true")
    p.add_argument("--physics", action="store_true", help="try and restore gravity during the guide")
    p.add_argument("--tours", action="store_true")
    p.add_argument("--shots", type=Path)
    p.add_argument("--disposable", action="store_true", required=True)
    opt = p.parse_args()
    c = Client(opt.ctl, opt.socket)
    if opt.shots:
        opt.shots.mkdir()
    result = {}
    with opt.out.open("x", encoding="utf8") as out:
        try:
            if opt.guide or opt.physics:
                guide(c, result, opt.shots, opt.physics)
                if opt.physics:
                    require("physics" in result["guide"], "no physics panel")
            visit(c, result, opt.shots)
            if opt.tours:
                playback(c, result)
            result["ok"] = True
        finally:
            print(json.dumps(result, indent=2), file=out)


if __name__ == "__main__":
    main()

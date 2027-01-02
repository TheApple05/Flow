"""Inspect live water from fixed cameras in a fresh copy of the public Cove.

Uses the unmodified client's control protocol. Frames are for visual review.
The main tour keeps running. --matched then holds the simulation to compare
rendering styles against one water packet and verifies the spring resumes.
"""

import argparse
import json
import re
from pathlib import Path

from flow_basin import require
from flow_cove_run import discharge, status
from flow_cove_server import install
from flow_loopback import PLAYERS, instance
from flow_recovery import receipt
from flow_take import VIEWS, settings, view_clearance, view_settings
from flow_water_check import read


def views(c, output, result):
    for command in ("gamemode spectator @s", "weather clear 12000", "time set noon"):
        c.command(command)
    c.call("key", "f1", "tap")
    c.call("wait", 60)
    initial = result["initial"] = settings(c)
    require(initial[0] == "smooth", f"default style {initial}")
    frames = result["frames"] = []
    for style, angles in (
        ("smooth", ("curtain", "below", "window", "crest", "estuary", "waterline", "cliffs")),
        ("realistic", ("below", "crest", "curtain")),
        ("voxel", ("below", "crest", "curtain")),
        ("geometry", ("below", "crest")),
    ):
        setting = "smooth" if style == "geometry" else style
        c.command("flowstyle " + setting)
        c.command("flowstyle quality high")
        c.command("flowstyle effect optics " + str(style != "geometry").lower())
        expect = (setting, "high", style != "geometry")
        actual = settings(c)
        require(actual == expect, f"wanted {expect}, got {actual}")
        for view in angles:
            position, target = VIEWS[view]
            c.command("time set noon")
            c.command("tp @s " + " ".join(str(v) for v in position))
            c.call("wait", 8)
            c.call("wait-for", "loaded", "--timeout", 60)
            c.call("look-at", *target)
            c.call("wait", 48)
            row = status(c)
            name = style + "-" + view
            eye = view_clearance(c, position)
            c.call("screenshot", output / (name + ".png"))
            frames.append(dict(name=name, position=position, target=target, settings=actual,
                               water=row, eye_volume=eye))
    last = [r["water"] for r in frames]
    result["continuous_steps"] = sum(discharge(a, b) for a, b in zip(last, last[1:]))
    require(all(r["edits"] == last[0]["edits"] for r in last), "unexpected volume edits")
    c.command("flowstyle reset")


def matched_styles(c, output, result, view="curtain", check_return=False):
    """Use the same camera, server state and received surface in all views."""
    position, target = VIEWS[view]
    c.command("tp @s " + " ".join(map(str, position)))
    c.call("wait", 12)
    c.call("wait-for", "loaded", "--timeout", 60)
    c.command("time set noon")
    c.call("look-at", *target)
    c.call("wait", 55)
    group = result["matched"] = dict(position=position, target=target, frames=[])
    if check_return:
        # Establish the initial cloud before we interrupt it. The diagnostic
        # must preserve that history even if the clock has stopped.
        for option in ("smooth", "quality high", "effect optics true"):
            c.command("flowstyle " + option)
        c.call("wait", 28)
    c.command("tick freeze")
    try:
        c.call("wait", 12)
        frozen = group["water"] = status(c)
        packet = None
        views = ["smooth", "realistic", "voxel", "geometry"]
        inspect_bank = check_return and view == "channel"
        if inspect_bank:
            views.append("wetness-off")
        for label in (*views, "smooth-return"):
            style = label if label in ("realistic", "voxel") else "smooth"
            optics = label != "geometry"
            c.command("flowstyle " + style)
            c.command("flowstyle quality high")
            c.command("flowstyle effect optics " + str(optics).lower())
            if inspect_bank and label in ("wetness-off", "smooth-return"):
                c.command("flowstyle effect wetness " + str(label != "wetness-off").lower())
            c.call("wait", 8)
            marker = c.call("events", "--limit", 1)["last"]
            actual = settings(c)
            require(actual == (style, "high", optics), f"{label} was {actual}")
            lines = [e["text"] for e in c.call("events", "--since", marker)["events"]
                     if e["event"] == "chat" and "disabled effects" in e["text"]]
            m = re.search(r"shore local step=(\d+) quads=(\d+)", " ".join(lines))
            require(m and int(m[2]) > 0, f"no local surface for {label}: {lines}")
            step, quads = map(int, m.groups())
            if inspect_bank:
                wet = not any("wetness" in line.split("disabled effects", 1)[1] for line in lines)
                require(wet == (label != "wetness-off"), f"wrong bank setting for {label}")
                if not wet:
                    removed = group["frames"][0]["draw"] - quads
                    require(removed > 0, "no change when disabling bank and film geometry")
                    group["wet_quads"] = removed
            if packet is None:
                packet = step
                require(0 <= frozen["step"] - step <= 8, f"old water packet {step}")
            require(step == packet, "client received a different surface")
            require(status(c) == frozen, "style changed the authoritative water")
            filename = (view if check_return else "matched") + "-" + label + ".png"
            c.call("screenshot", output / filename)
            group["frames"].append(dict(label=label, draw=quads, packet=step, settings=actual, file=filename))
        group["return_delta"] = group["frames"][-1]["draw"] - group["frames"][0]["draw"]
    finally:
        c.command("tick unfreeze")
        c.command("flowstyle reset")
    c.call("wait", 25)
    resumed = group["resumed"] = status(c)
    group["supply_steps"] = discharge(frozen, resumed)


def study(c, output, result):
    """Compare waterfall edges and bed visibility on held server states."""
    for command in ("gamemode spectator @s", "weather clear 12000", "time set noon"):
        c.command(command)
    c.call("key", "f1", "tap")
    c.call("wait", 60)
    frames = result["frames"] = []
    for view in ("curtain", "channel", "crest", "estuary", "window"):
        sample = {}
        matched_styles(c, output, sample, view, True)
        frames.append(dict(view=view, **sample["matched"]))
    changed = {g["view"]: g["return_delta"] for g in frames if g["return_delta"]}
    result["changed"] = changed
    require(not changed, f"changed geometry after returning to Smooth: {changed}")


def lake_marker(c, output, site):
    """Change only a small patch of air in the disposable lake scene."""
    from flow_boats import observer

    box = (-2, 196, -138, 4, 202, -138)
    corners = " ".join(map(str, box))
    before = c.blocks(box)
    ends = [c.call("block", *p) for p in (box[:3], box[3:])]
    require(all(b["loaded"] and b["state"] == "minecraft:air" for b in ends)
            and set(before.values()) <= {"air"}, f"lake marker space occupied {before}")
    record = site["marker"] = dict(box=box, material="red_concrete",
                                   before=site["frames"][-1]["file"], samples=[])
    c.command("flowstyle realistic")
    c.command("flowstyle quality high")

    def sample(label):
        c.call("wait", 32)
        actual = settings(c)
        require(actual == ("realistic", "high", True), f"{label} settings {actual}")
        terrain = observer(c, "flowstyle terrain", "inland=")
        name = f"lake-{label}.png"
        c.call("screenshot", output / name)
        record["samples"].append(dict(file=name, settings=actual, terrain=terrain))
        return c.blocks(box)

    try:
        c.command(f"fill {corners} red_concrete keep")
        filled = sample("marker")
        require(len(filled) == 49 and set(filled.values()) == {"red_concrete"},
                f"incomplete lake marker {filled}")
    finally:
        c.command(f"fill {corners} air replace red_concrete")
    require(sample("cleared") == before, "lake marker did not clear")
    record["restored"] = len(filled)
    c.command("flowstyle reset")


def inland(c, output, result, *, edit=False):
    """Revisit the travel cameras after loading. Keep the water fixed per site."""
    from flow_boats import observer
    from flow_cove_sites import SITE_VIEWS

    sites = result["inland"] = {}
    for place in ("lake", "creek", "lagoon"):
        position, target = SITE_VIEWS[place]
        c.command("flow show " + place)
        c.call("wait", 15)
        c.call("wait-for", "loaded", "--timeout", 60)
        c.command("time set noon")
        c.call("wait", 64)
        state = c.call("state")
        require(state["player"]["block_pos"] == list(position), f"missed {place}")
        require(state["gamemode"] == "spectator", f"expected spectator at {place}")
        site = sites[place] = dict(position=position, target=target, frames=[])
        c.command("tick freeze")
        try:
            c.call("wait", 12)
            before = site["water"] = status(c, travelling=True)
            for style, quality in (("smooth", "auto"), ("smooth", "high"), ("realistic", "high")):
                c.command("flowstyle " + style)
                c.command("flowstyle quality " + quality)
                c.call("wait", 16)
                marker = c.call("events", "--limit", 1)["last"]
                actual = settings(c)
                require(actual == (style, quality, True), f"{place} settings {actual}")
                lines = c.call("events", "--since", marker)["events"]
                line = " ".join(e["text"] for e in lines if e["event"] == "chat")
                radius = re.search(r"\((\d+) block radius\)", line)
                require(radius, f"missing radius at {place}")
                terrain = observer(c, "flowstyle terrain", "inland=")
                name = f"{place}-{style}-{quality}.png"
                c.call("screenshot", output / name)
                site["frames"].append(dict(file=name, settings=actual, radius=int(radius[1]),
                                           terrain=terrain))
            if place == "lagoon":
                # Same sun, bottom, camera and water packet. Leave all other
                # optical effects on while checking the local light switch.
                site["light"] = []
                for enabled in (False, True):
                    c.command("flowstyle effect caustics " + str(enabled).lower())
                    c.call("wait", 16)
                    style, light = view_settings(c)
                    require(style == ("realistic", "high", True), "style changed with light")
                    require(light == enabled, f"wrong caustics switch {light}")
                    terrain = observer(c, "flowstyle terrain", "inland=")
                    require(terrain["inland"] == site["frames"][-1]["terrain"]["inland"],
                            "lighting comparison changed the submitted water")
                    name = "lagoon-light-return.png" if enabled else "lagoon-light-off.png"
                    c.call("screenshot", output / name)
                    site["light"].append(dict(file=name, caustics=enabled, terrain=terrain))
            after = status(c, travelling=True)
            require(all(before[k] == after[k] for k in ("step", "stored", "feed", "in", "out")),
                    f"water changed at {place}")
        finally:
            c.command("tick unfreeze")
            c.command("flowstyle reset")
        if edit and place == "lake":
            lake_marker(c, output, site)
    c.command("flow show cove")
    c.call("wait-for", "loaded", "--timeout", 60)
    c.call("wait", 48)
    result["inland_return"] = status(c)


def split(c, output, result):
    """Intercept part of the feed in a disposable copy of Cascade Cove."""
    for command in ("gamemode spectator @s", "weather clear 12000", "time set noon",
                    "flowstyle realistic", "flowstyle quality high", "flow waves 0",
                    "flow tide false", "flow shoreeffect rain false",
                    "flow shoreeffect evaporation false", "tp @s 6.5 126 7.5"):
        c.command(command)
    c.call("wait-for", "loaded", "--timeout", 60)
    c.call("look-at", -0.5, 126.5, -7)
    c.call("key", "f1", "tap")
    c.call("wait", 145)
    frames = result["frames"] = []

    def capture(label):
        water = status(c)
        marker = c.call("events", "--limit", 1)["last"]
        settings(c)
        lines = " ".join(row["text"] for row in c.call("events", "--since", marker)["events"]
                         if row["event"] == "chat")
        fields = {name: int(n) for name, n in re.findall(
            r"\b(contacts|drop_cm|plumes|mist_quads)=(\d+)", lines)}
        frames.append(dict(label=label, water=water, render=fields))
        c.call("screenshot", output / (label + ".png"))
        require(len(fields) == 4 and fields["mist_quads"] <= 8, lines)
        return fields

    shelf = "-5 125 -10 -1 125 -2"
    before = capture("open")
    require(before["contacts"] > 0 and before["drop_cm"] < 3000, before)
    c.command("fill " + shelf + " gold_block keep")
    try:
        c.call("wait", 134)
        high = capture("shelf")
        require(high["drop_cm"] > 4500 and high["plumes"] >= 2 and high["mist_quads"], high)
        c.command("tp @s 6.5 65 7.5")
        c.call("wait", 12)
        c.call("look-at", 1, 63.6, -3)
        c.call("wait", 10)
        low = capture("pool")
        require(low["drop_cm"] > 4500 and low["plumes"] >= 2 and low["mist_quads"], low)
        c.command("flowstyle effect mist false")
        c.call("wait", 22)
        off = capture("without-mist")
        require(off["contacts"] and not off["mist_quads"] and not off["plumes"], off)
        c.command("flowstyle effect mist true")
    finally:
        c.command("fill " + shelf + " air replace gold_block")
    c.call("wait", 144)
    after = capture("released")
    require(after["contacts"] > 0 and after["drop_cm"] < 3000 and after["mist_quads"], after)
    result["continuous_steps"] = sum(discharge(a["water"], b["water"])
                                     for a, b in zip(frames, frames[1:]))


def offshore(c, output, result):
    """Test the incident field, a full-width obstruction and camera crossing."""
    for command in ("gamemode spectator @s", "weather clear 12000", "time set noon",
                    "flowstyle smooth", "flowstyle quality high", "tp @s 1.5 76 8"):
        c.command(command)
    c.call("wait-for", "loaded", "--timeout", 60)
    c.call("key", "f1", "tap")
    c.call("look-at", 0, 62.7, 39)
    frames = result["frames"] = []
    attempts = result["checks"] = {}

    def capture(name, expect):
        c.call("wait", 36)
        readings = attempts[name] = []
        for _ in range(6):
            marker = c.call("events", "--limit", 1)["last"]
            actual = settings(c)
            lines = [e["text"] for e in c.call("events", "--since", marker)["events"]
                     if e["event"] == "chat" and "disabled effects" in e["text"]]
            m = re.search(r"shore local step=(\d+) quads=(\d+).*?offshore=(\d+)", " ".join(lines))
            require(m, f"missing offshore telemetry {lines}")
            step, quads, outside = map(int, m.groups())
            row = status(c)
            readings.append(dict(step=step, draw=quads, outside=outside, water=row["step"]))
            if quads and abs(step-row["step"]) <= 16 and (outside > 0) == expect:
                break
            c.call("wait", 15)
        else:
            c.call("screenshot", output / (name + "-unresolved.png"))
            raise RuntimeError(f"surface did not follow boundary for {name}: {readings}")
        require(row["error"] == 0 and outside <= quads, "bad ledger or mesh size")
        c.call("screenshot", output / (name + ".png"))
        frames.append(dict(name=name, settings=actual, draw=quads, offshore=outside, water=row))

    capture("offshore-inlet", True)
    c.command("flow waves 172")
    capture("offshore-swell", True)
    c.command("flowstyle effect optics false")
    capture("offshore-geometry", True)
    c.command("flowstyle effect optics true")
    # Full source water on the fourth row is necessary for any surveyed
    # strip. Never alter the player's world. This save is a disposable copy.
    wall = "-16 62 31 15 62 31"
    c.command(f"fill {wall} blue_concrete replace water")
    try:
        capture("offshore-wall", False)
    finally:
        c.command(f"fill {wall} water replace blue_concrete")
    capture("offshore-reopened", True)
    c.command("flow tide false")
    capture("offshore-closed", False)
    c.command("flow tide true")
    c.command("flow waves 100")
    c.command("tp @s 10.5 61.5 32.5")
    c.call("wait", 5)
    c.call("look-at", 10, 63, 46)
    capture("offshore-waterline", True)
    rows = [frame["water"] for frame in frames]
    result["continuous_steps"] = sum(discharge(a, b) for a, b in zip(rows, rows[1:]))
    require(rows[5]["ocean"] == 0 and rows[6]["ocean"] == 1, "wrong sea switch")
    c.command("flowstyle reset")


def scan_horizon(path):
    """Measure a step at the level camera's horizon, retaining nearby rows for context."""
    from PIL import Image

    with Image.open(path) as im:
        w, h = im.size
        require((w, h) == (1024, 576), "unexpected viewport")
        cut = im.convert("RGB").crop((w // 8, h // 2 - 10, 7 * w // 8, h // 2 + 10))
    def change(row):
        return [max(abs(a-b) for a, b in zip(cut.getpixel((x, row-1)), cut.getpixel((x, row))))
                for x in range(cut.width)]
    rows = [change(i) for i in range(1, 20)]
    jumps = [sum(v >= 32 for v in row) for row in rows]
    longest = 0
    for row in rows:
        run = 0
        for v in row:
            run = run + 1 if v >= 32 else 0
            longest = max(longest, run)
    return dict(width=cut.width, above_31=jumps, centre=jumps[9], peak=max(jumps),
                peak_row=h//2 - 9 + jumps.index(max(jumps)), contiguous=longest,
                adjacent_peak=max(jumps[8:11]), other_peak=max(jumps[:8]+jumps[11:]))


def scan_ceiling(path):
    """At the low eye, measure the strongest vertical change between the
    underside and open water. Stay inside the channel to miss both banks."""
    from statistics import median

    from PIL import Image

    with Image.open(path) as im:
        require(im.size == (1024, 576), "unexpected viewport")
        p = im.convert("RGB")
    deltas = []
    for x in range(354, 670):
        rows = [p.getpixel((x, y)) for y in range(259, 349)]
        deltas.append(
            max(abs(sum(rows[k + 4]) - sum(rows[k])) / 3 for k in range(len(rows) - 4))
        )
    return {
        "columns": len(deltas),
        "median": round(median(deltas), 2),
        "above_31": sum(v >= 32 for v in deltas),
        "water": [p.getpixel((512, y)) for y in (252, 384)],
    }


def scan_inlet(path):
    """Follow the pale port-side wedge at the fixed high eye in the Cove.

    Measure across four pixels within a strip on either side of the
    observed boundary. Keep the same strip even if the line disappears.
    """
    from statistics import median

    from PIL import Image

    with Image.open(path) as im:
        require(im.size == (1024, 576), "unexpected viewport")
        pixels = im.convert("RGB")
    steps = []
    for y in range(336, 424):
        x = round(512 - 3.25 * (y - 288))
        row = range(max(2, x - 60), x + 61)
        steps.append(
            max(
                abs(sum(pixels.getpixel((i - 2, y))) - sum(pixels.getpixel((i + 2, y))))
                / 3
                for i in row
            )
        )
    return {
        "rows": len(steps),
        "median": round(median(steps), 2),
        "above_31": sum(s >= 32 for s in steps),
        "peak": round(max(steps), 2),
    }


def transect(c, output, result):
    """Move a level eye through one frozen swell. Do not infer immersion from the feet."""
    group = result["transect"] = dict(poses=[])
    c.command("flowstyle smooth")
    c.command("flowstyle quality high")
    c.command("flowstyle effect droplets false")
    c.command("tick freeze")
    try:
        c.call("wait", 8)
        before = status(c)
        # Arrival time can vary on a slow client. Match the incident
        # wave phase where possible and always report the observed step.
        target = max(480, ((before["step"] + 119) // 120) * 120)
        gap = target - before["step"]
        if gap:
            c.command(f"tick step {gap}")
            c.call("wait", gap + 15)
        frozen = group["water"] = status(c)
        require(frozen["step"] == target, f"expected step {target}")
        if gap:
            require(discharge(before, frozen) == gap, "interrupted tide during alignment")
        packet = None
        for name, height in (("under", 62.12), ("level", 62.89), ("lip", 63.12), ("high", 64.35)):
            pose = (10.5, height, 32.5, 0, 0)
            c.call("camera", "pose", *pose, "--fov", 70)
            c.call("wait", 14)
            for style in ("smooth", "realistic", "geometry"):
                lit = style != "geometry"
                aim = style if lit else "smooth"
                c.command("flowstyle " + aim)
                c.command("flowstyle effect optics " + str(lit).lower())
                c.call("wait", 8)
                marker = c.call("events", "--limit", 1)["last"]
                require(settings(c) == (aim, "high", lit), f"missed {style}")
                chat = " ".join(event["text"] for event in c.call("events", "--since", marker)["events"]
                                if event["event"] == "chat" and "disabled effects" in event["text"])
                m = re.search(r"shore local step=(\d+) quads=(\d+).*?offshore=(\d+)", chat)
                require(m and int(m[3]) > 0, f"missing swell {chat}")
                step, draw, outside = map(int, m.groups())
                if packet is None:
                    packet = step
                require(packet == step and 0 <= target-step <= 8, "missed the held observation")
                path = output / f"plane-{name}-{style}.png"
                c.call("screenshot", path)
                group["poses"].append(dict(file=path.name, eye=pose, fov=70, packet=step, draw=draw,
                                           outside=outside, scan=scan_horizon(path)))
                if name == "high":
                    group["poses"][-1]["inlet"] = scan_inlet(path)
                elif name == "under":
                    group["poses"][-1]["ceiling"] = scan_ceiling(path)
                    group["poses"][-1]["violet_pixels"] = violet_pixels(path)
                require(status(c) == frozen, "style changed water during transect")
    finally:
        c.call("camera", "off")
        c.command("tick unfreeze")
        c.command("flowstyle reset")
    c.call("wait", 18)
    group["resumed"] = discharge(frozen, status(c))


def violet_pixels(path):
    """Flag the cool square motes seen below the same cliff on alpha.50."""
    from PIL import Image

    with Image.open(path) as image:
        require(image.size == (1024, 576), "unexpected underwater viewport")
        rgb = image.convert("RGB")
        return sum(
            n
            for n, (r, g, b) in rgb.getcolors(maxcolors=rgb.width * rgb.height)
            if r < 115 and abs(r - g) <= 16 and b - max(r, g) >= 30
        )


def window_particles(c, output, result):
    """Follow the animated water through a particle setting change and back."""

    def particles():
        return c.call("options-get", "particles")["options"]["particles"]["value"]

    original = particles()
    rows = result["motes"] = []
    try:
        for command in (
            "time set noon",
            "weather clear 12000",
            "flowstyle realistic",
            "flowstyle quality high",
            "flowstyle effect optics true",
            "flowstyle effect droplets false",
            "flowstyle effect sediment true",
            "tp @s 2.5 59 17.5",
        ):
            c.command(command)
        c.call("wait", 18)
        c.call("look-at", 1, 65.5, 14)
        for label, level in (("all", 0), ("minimal", 2), ("restored", 0)):
            c.call("options-set", "particles", level)
            require(particles() == level, "particle setting did not change")
            c.call("wait", 95)
            path = output / f"window-{label}.png"
            row = {"file": path.name, "particles": level, "water": status(c)}
            c.call("screenshot", path)
            row["violet_pixels"] = violet_pixels(path)
            marker = c.call("events", "--limit", 1)["last"]
            require(
                settings(c) == ("realistic", "high", True), "missed the selected style"
            )
            chat = " ".join(
                event["text"]
                for event in c.call("events", "--since", marker)["events"]
                if event["event"] == "chat" and "disabled effects" in event["text"]
            )
            grains = re.search(r"\bgrains=(\d+)", chat)
            row["grains"] = int(grains[1]) if grains else None
            rows.append(row)
            require(row["water"]["error"] == 0, "underwater balance")
    finally:
        c.call("options-set", "particles", original)
        c.command("flowstyle reset")
    require(particles() == original, "particle preference changed")
    require(discharge(rows[0]["water"], rows[-1]["water"]) > 0, "spring stalled")
    # The live simulation and random samples differ. Preserve all three
    # pictures and readings for review instead of assuming a fixed count.
    print(
        "Underwater (violet pixels, grains)",
        [(r["violet_pixels"], r["grains"]) for r in rows],
        flush=True,
    )


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for key in ("client", "ctl", "resources", "showcase", "output"):
        p.add_argument("--" + key, required=True, type=Path)
    test = p.add_mutually_exclusive_group()
    test.add_argument("--matched", action="store_true", help="compare styles on a held water packet")
    test.add_argument("--offshore", action="store_true", help="interrupt incident waves in a disposable save")
    test.add_argument("--split", action="store_true", help="intercept half a fall on a shelf")
    test.add_argument("--study", action="store_true", help="five close comparisons and a strict return check")
    p.add_argument("--inland", action="store_true", help="include the lake, creek and lagoon after --study")
    p.add_argument("--lake-edit", action="store_true", help="place and remove a marker beyond the local surface")
    p.add_argument("--transect", action="store_true", help="check both faces of a held swell")
    p.add_argument("--window-particles", action="store_true", help="follow the live submerged window before and after changing particle density")
    a = p.parse_args()
    if a.lake_edit and not a.inland:
        p.error("--lake-edit needs --inland")
    if a.inland and not a.study:
        p.error("--inland needs --study")
    if a.window_particles and not a.offshore:
        p.error("--window-particles needs --offshore")
    if a.transect and not a.offshore:
        p.error("--transect needs --offshore")
    a.lan = True
    a.capture_size = (1024, 576)
    a.render_distance = 7
    a.output.mkdir()
    world = a.output / PLAYERS[0] / "saves" / "CascadeCove"
    result = dict(build=receipt(a.client), world=install(a.showcase, world),
                  size=a.capture_size, distance=a.render_distance, fps_cap=24)
    with (a.output / "coast.json").open("x", encoding="utf8") as out:
        try:
            with instance(a, "coast", PLAYERS[0]) as c:
                if a.split:
                    split(c, a.output, result)
                elif a.study:
                    study(c, a.output, result)
                    if a.inland:
                        inland(c, a.output, result, edit=a.lake_edit)
                elif a.offshore:
                    offshore(c, a.output, result)
                    if a.transect:
                        transect(c, a.output, result)
                    if a.window_particles:
                        window_particles(c, a.output, result)
                else:
                    views(c, a.output, result)
                if a.matched:
                    matched_styles(c, a.output, result)
            saved = result["saved"] = read((world / "horizon-mod-data/flow/shore.bin").read_bytes())
            require(saved["step"] >= result["frames"][-1]["water"]["step"], "save lagged")
            result["ok"] = True
        finally:
            print(json.dumps(result, indent=2), file=out)


if __name__ == "__main__":
    main()

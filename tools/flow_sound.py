"""Measure Flow in Horizon's own floating-point audio output on a fresh Cove.

Use a disposable instance, music off, only ambient enabled. The game writes
the WAVs locally. The JSON report contains levels, never sound files or paths.
"""

import argparse
import array
import itertools
import json
import math
import struct
import sys
import time
from pathlib import Path

from flow_basin import Client, require
from flow_cove_run import status


def analyze(path):
    raw = path.read_bytes()
    tag, size, fmt, length, kind, channels, rate, _, align, bits, data, n = (
        struct.unpack_from("<4sI8sIHHIIHH4sI", raw)
    )
    require(
        tag == b"RIFF"
        and fmt == b"WAVEfmt "
        and data == b"data"
        and size + 8 == len(raw) == n + 44
        and length == 16
        and kind == 3
        and bits == 32
        and align == channels * 4
        and channels >= 2
        and n % align == 0
        and n >= rate * align,
        "expected one second or more of finished Horizon multichannel float WAV",
    )
    audio = array.array("f")
    audio.frombytes(raw[44:])
    if sys.byteorder != "little":
        audio.byteswap()
    require(all(map(math.isfinite, audio)), "invalid sample")
    # Stereo is the first pair in the PCM stream. The absolute gain is kept
    # very low on this test instance. Compare channels and relative levels.
    pair = [audio[k::channels] for k in (0, 1)]
    powers = [math.fsum(x * x for x in side) / len(side) for side in pair]
    energy = sum(powers)
    residual = sum(
        math.fsum((x - y) ** 2 for x, y in itertools.pairwise(side)) / (len(side) - 1)
        for side in pair
    )
    return {
        "channels": channels,
        "hz": rate,
        "frames": n // align,
        "peak": max(map(abs, audio)),
        "rms": math.sqrt(energy / 2),
        "pan": (powers[1] - powers[0]) / energy if energy else 0,
        "difference_ratio": residual / energy if energy else 0,
    }


def take(c, folder, key):
    c.call("wait", 28)
    path = (folder / (key + ".wav")).resolve()
    require(not path.exists(), "use a new audio folder")
    c.call("audio", "record", "start", path)
    try:
        time.sleep(2.25)
    finally:
        c.call("audio", "record", "stop")
    result = analyze(path)
    print(key, result, flush=True)
    return result


def sample(c, folder, materials=False):
    status(c)
    c.command("gamemode spectator @s")
    c.command("weather clear 600")
    c.command("time set noon")
    c.command("tp @s 0.5 65.5 10.5 90 0")
    c.call("wait-for", "loaded", "--timeout", 50)
    c.call("wait", 90)
    defaults = {
        "fall": 60,
        "surf": 55,
        "creek": 45,
        "spray": 30,
        "bubbles": 40,
        "rainfall": 25,
    }

    def volume(name, level):
        marker = c.call("events", "--limit", 1)["last"]
        c.command(f"flowstyle volume {name} {level}")
        c.call("wait-for", "chat", f"{name} {level}%", "--since", marker, "--timeout", 8)

    report = {}
    try:
        for name in defaults:
            volume(name, 0)
        report["quiet"] = take(c, folder, "quiet")
        volume("fall", 100)
        report["west"] = take(c, folder, "west")
        c.command("tp @s 0.5 65.5 10.5 -90 0")
        report["east"] = take(c, folder, "east")
        wall = "-5 65 3 5 70 6"
        box = tuple(map(int, wall.split()))
        require(not c.blocks(box), "wall site is occupied")
        c.command("fill " + wall + " stone")
        try:
            c.call("wait", 8)
            blocks = c.blocks(box)
            require(
                len(blocks) == 11 * 6 * 4 and set(blocks.values()) == {"stone"},
                "acoustic barrier incomplete",
            )
            report["wall"] = take(c, folder, "wall")
        finally:
            c.command("fill " + wall + " air replace stone")
        c.call("wait", 8)
        require(not c.blocks(box), "acoustic barrier still present")
        report["open"] = take(c, folder, "open")
        c.command("tp @s 0.5 59 10.5 -90 0")
        report["dive"] = take(c, folder, "dive")
        volume("fall", 0)
        volume("bubbles", 100)
        c.command("tp @s 0.5 59.7 -4.5 0 0")
        report["bubbles"] = take(c, folder, "bubbles")
        if materials:
            volume("bubbles", 0)
            # Only in a disposable save. Stay clear of the liquid model and
            # place a temporary dry roof high over the cove. All three blocks
            # occupy the same plane. Horizon's weather mixer must be off.
            c.command("tp @s 0.5 195 10.5 0 0")
            roof = "-2 201 8 2 201 12"
            coords = tuple(map(int, roof.split()))
            c.call("wait", 30)
            require(not c.blocks(coords), "roof site is occupied")
            c.command("weather rain 600")
            c.call("wait", 125)
            try:
                volume("rainfall", 100)
                for material in ("oak_planks", "cherry_leaves[persistent=true]", "oak_planks"):
                    c.command(f"fill {roof} {material}")
                    c.call("wait", 14)
                    actual = c.blocks(coords)
                    name = material.split("[")[0]
                    require(len(actual) == 25 and all(
                        v.split("[")[0] == name for v in actual.values()
                    ), f"test roof did not switch to {name}")
                    key = name if name not in report else name + "_again"
                    report[key] = take(c, folder, key)
                volume("rainfall", 0)
                report["rain_muted"] = take(c, folder, "rain_muted")
            finally:
                c.command(f"fill {roof} air replace oak_planks")
                c.command(f"fill {roof} air replace cherry_leaves")
                c.command("weather clear 600")
                c.call("wait", 10)
            require(not c.blocks(coords), "temporary roof still present")
    finally:
        for name, level in defaults.items():
            volume(name, level)
        (folder / "levels.json").write_text(
            json.dumps(report, indent=2) + "\n", encoding="utf8"
        )
    require(
        min(report[k]["rms"] for k in ("west", "east", "open"))
        > report["quiet"]["rms"] * 2,
        "waterfall does not exceed the ambient control",
    )
    require(
        report["west"]["pan"] * report["east"]["pan"] < 0,
        "turning did not reverse sound",
    )
    require(
        report["wall"]["rms"] < report["open"]["rms"], "wall did not attenuate sound"
    )
    require(
        report["dive"]["difference_ratio"] < report["open"]["difference_ratio"],
        "dive did not lower the high-frequency component",
    )

    if materials:
        wood = [report[k] for k in ("oak_planks", "oak_planks_again")]
        leaf = report["cherry_leaves"]
        require(
            min(row["rms"] for row in [*wood, leaf]) > 2 * report["rain_muted"]["rms"],
            "weather source did not exceed the muted control",
        )
        require(
            leaf["difference_ratio"] > max(row["difference_ratio"] for row in wood),
            "leaf impacts lack high frequencies compared with the plank controls",
        )


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--ctl", required=True)
    p.add_argument("--socket", required=True)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument(
        "--disposable",
        required=True,
        action="store_true",
        help="fresh copy with default Flow volumes",
    )
    p.add_argument("--materials", action="store_true", help="add rain on wood, leaves and wood again")
    opts = p.parse_args()
    opts.out.mkdir()
    sample(Client(opts.ctl, opts.socket), opts.out, opts.materials)


if __name__ == "__main__":
    main()

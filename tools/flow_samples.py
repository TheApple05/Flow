"""Check Horizon frame, CPU and GPU timings and keep just the numeric series.

Run with TRIALS/summary.jsonl --write DEST.jsonl.gz after flow_perf --raw.
Use --read DEST.jsonl.gz with the published summary to repeat the checks.
"""

import argparse
import gzip
import json
import math
from pathlib import Path

from flow_basin import require

SCENES = {
    "gate": ("closed", "opening"),
    "cove": ("clear", "storm"),
    "lake": ("clear", "storm"),
}
MODES = {"stock", "empty", "baseline", "disabled", "simulation", "geometry", "flow"}


def verify(series, summary, name):
    require(
        set(series) == {"frame_ms", "cpu_ms", "gpu_ms"}, f"{name} unexpected fields"
    )
    for kind in ("frame", "cpu", "gpu"):
        data = series[kind + "_ms"]
        require(
            isinstance(data, list)
            and all(type(x) in (float, int) and math.isfinite(x) and x >= 0 for x in data),
            f"{name} invalid {kind} series",
        )
        n = len(data)
        if kind == "frame":
            require(n and n == summary["frames"], f"{name} missing frames")
            stats = summary
        else:
            stats = summary.get(kind)
            if not n:
                require(not stats, f"{name} missing {kind} series")
                continue
            require(stats, f"{name} missing {kind} summary")
        require(max(data) > 0, f"{name} invalid all-zero {kind} series")
        times = sorted(data)
        observed = {f"p{p}_ms": times[math.ceil(n * (p / 100)) - 1] for p in (50, 95, 99)}
        observed["max_ms"] = times[-1]
        total = math.fsum(times)
        if kind == "frame":
            tail = (n + 99) // 100
            observed.update(
                avg_fps=n * 1000 / total,
                low_1pct_fps=tail * 1000 / math.fsum(times[-tail:]),
                seconds=total / 1000,
            )
        else:
            observed["avg_ms"] = total / n
        for metric, value in observed.items():
            # The control endpoint serializes some single-precision inputs as
            # short decimal strings. Its means use double-precision sums.
            require(
                math.isclose(stats[metric], value, rel_tol=2e-6, abs_tol=1e-7),
                f"{name} inconsistent {kind} {metric}",
            )


def expected(path):
    seen = set()
    for line in path.read_text(encoding="utf8").splitlines():
        info = json.loads(line)
        run, mode = info["run"], info["mode"]
        require(type(run) is int and run > 0 and mode in MODES, "invalid trial")
        for scene in SCENES[info["scenario"]]:
            key = f"{run}-{mode}/{scene}.json"
            require(key not in seen, "duplicate " + key)
            seen.add(key)
            yield key, info[scene]
    require(seen, "empty summary")


def archive(summary, output):
    with output.open("xb") as raw, gzip.GzipFile(
        fileobj=raw, mode="wb", filename="", compresslevel=3, mtime=0
    ) as writer:
        for key, stats in expected(summary):
            series = json.loads((summary.parent / key).read_bytes())
            verify(series, stats, key)
            row = json.dumps([key, series], separators=(",", ":"), allow_nan=False)
            writer.write(row.encode("ascii") + b"\n")


def confirm(summary, source):
    count = 0
    frames = 0
    with gzip.open(source, "rt", encoding="ascii") as f:
        for key, stats in expected(summary):
            actual, series = json.loads(next(f))
            require(key == actual, "missing or out-of-order trial " + key)
            verify(series, stats, key)
            frames += stats["frames"]
            count += 1
        require(not f.readline(), "unexpected extra trial")
    print(f"Verified {frames:,} frames across {count} windows")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("summary", type=Path)
    group = p.add_mutually_exclusive_group(required=True)
    group.add_argument("--read", type=Path)
    group.add_argument("--write", type=Path)
    args = p.parse_args()
    if args.write:
        archive(args.summary, args.write)
    confirm(args.summary, args.read or args.write)


if __name__ == "__main__":
    main()

"""Summarize the five paired trials produced by flow_perf.py."""

import argparse
import json
import statistics
from pathlib import Path

from flow_samples import SCENES


def interval(diffs):
    # 95% two-sided Student t interval for five paired runs.
    mean = statistics.mean(diffs)
    half = 2.776445 * statistics.stdev(diffs) / len(diffs) ** 0.5
    return mean, half


def breakdown(scene, records):
    """Report the cost of each additional feature on the same five trials."""
    print("Phase means, milliseconds per frame (CPU and GPU overlap)")
    for name, runs in records.items():
        times = [runs[i][scene] for i in range(1, 6)]
        if not all("phases_avg_ms" in t for t in times):
            continue
        values = {}
        for key in ("cpu", "gpu"):
            if all("avg_ms" in row.get(key, {}) for row in times):
                values[key] = statistics.mean(row[key]["avg_ms"] for row in times)
        for key in sorted(times[0]["phases_avg_ms"]):
            values[key] = statistics.mean(row["phases_avg_ms"][key] for row in times)
        if all("bytes" in row.get("after", {}) for row in runs.values()):
            # This counter covers both timers, setup between them and live queries.
            values["replicated_KiB_per_trial"] = statistics.mean(
                (r["after"]["bytes"] - r["before"]["bytes"]) / 1024
                for r in runs.values()
            )
        print(name, " ".join(f"{k}={v:.4f}" for k, v in values.items()))
    print("Paired FPS change and extra time per frame (microseconds, 95% CI)")
    for base, new in [
        ("stock", "empty"),
        ("empty", "disabled"),
        ("empty", "flow"),
        ("disabled", "simulation"),
        ("simulation", "geometry"),
        ("geometry", "flow"),
        ("disabled", "flow"),
        ("baseline", "flow"),
    ]:
        if not (base in records and new in records):
            continue
        pairs = [
            tuple(records[k][i][scene]["avg_fps"] for k in (base, new))
            for i in range(1, 6)
        ]
        if any(min(a, b) <= 0 for a, b in pairs):
            raise ValueError("positive FPS needed for phase comparison")
        pct, width = interval([100 * (b / a - 1) for a, b in pairs])
        us, spread = interval([1e6 / b - 1e6 / a for a, b in pairs])
        print(
            f"{base} -> {new}: {pct:+.2f}% [{pct - width:+.2f}, {pct + width:+.2f}]"
            f" {us:+.2f} us [{us - spread:+.2f}, {us + spread:+.2f}]"
        )


parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--breakdown", action="store_true", help="compare mode pairs and phases")
parser.add_argument("summaries", nargs="+", type=Path)
args = parser.parse_args()
records = {}
conditions = set()
for filename in args.summaries:
    for row in filename.read_text(encoding="utf-8").splitlines():
        value = json.loads(row)
        runs = records.setdefault(value["mode"], {})
        if value["run"] in runs:
            raise ValueError(f"duplicate {value['mode']} run {value['run']}")
        runs[value["run"]] = value
        conditions.add(
            (
                value.get("scenario", "gate"),
                value.get("render_distance"),
                tuple(value.get("position", ())),
                tuple(value.get("target", ())),
                value.get("quality", "auto"),
                value.get("world_sha256"),
                value.get("seconds_per_window"),
                json.dumps(value.get("graphics"), sort_keys=True),
            )
        )
if len(conditions) != 1 or set(records.get("stock", {})) != set(range(1, 6)):
    raise ValueError("require one setup with the same map and five stock trials")
scenario, distance, position, target, quality, world, seconds, graphics = conditions.pop()
if scenario == "lake" and (distance != 7 or len(position) != 3 or len(target) != 3):
    raise ValueError("require the seven-chunk lake camera and target")
print(f"{scenario}  preset {quality}  map {world or 'generated'}")
if seconds is not None:
    print(f"{seconds} seconds per window")
for scene in SCENES[scenario]:
    print(scene)
    for name, runs in records.items():
        if sorted(runs) != list(range(1, 6)):
            raise ValueError(f"{name} needs runs 1 through 5")
        print(name)
        if scene in ("opening", "storm") and all("memory" in r for r in runs.values()):
            for field in ("resident_bytes", "peak_bytes"):
                mib = [r["memory"][field] / 2**20 for r in runs.values()]
                print(
                    f"{field:16} mean {statistics.mean(mib):.1f} MiB "
                    f"range {min(mib):.1f}–{max(mib):.1f} MiB"
                )
        if (
            name != "stock"
            and len(
                {
                    (
                        r.get("loader"),
                        r.get("package_sha256"),
                        r.get("native_source"),
                        r.get("horizon"),
                    )
                    for r in runs.values()
                }
            )
            > 1
        ):
            raise ValueError("cannot combine different builds of " + name)
        for metric in ("avg_fps", "low_1pct_fps", "p99_ms", "max_ms", "tick_p95_ms"):
            if not all(
                metric in v[scene] for v in [*records["stock"].values(), *runs.values()]
            ):
                if metric == "tick_p95_ms":
                    print(
                        "p95 server tick time unavailable. Overall parity unverified."
                    )
                    continue
                raise ValueError("missing " + metric)
            items = [runs[i][scene][metric] for i in range(1, 6)]
            if any(records["stock"][i][scene][metric] <= 0 for i in range(1, 6)):
                print(
                    f"{metric}: stock value at or below resolution. Parity unverified."
                )
                continue
            diffs = [
                100 * (x / records["stock"][i][scene][metric] - 1)
                for i, x in enumerate(items, 1)
            ]
            mean, half = interval(diffs)
            band = {"avg_fps": 1, "low_1pct_fps": 3, "p99_ms": 3, "tick_p95_ms": 3}.get(
                metric
            )
            label = ""
            if band and name != "stock":
                if abs(mean) + half <= band:
                    label = f" inside ±{band}%"
                elif abs(mean) - half > band:
                    label = (
                        " regression"
                        if (mean > 0) == metric.endswith("_ms")
                        else " improvement"
                    )
                else:
                    label = " inconclusive"
            print(
                f"{metric:12} {statistics.mean(items):8.3f} sd {statistics.stdev(items):6.3f}"
                f" worst {max(items) if metric.endswith('ms') else min(items):8.3f}"
                f" paired {mean:+.2f}% [{mean - half:+.2f}, {mean + half:+.2f}]{label}"
            )
    if args.breakdown:
        breakdown(scene, records)

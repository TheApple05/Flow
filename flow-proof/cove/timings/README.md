# Flow 0.2.0-alpha.1 performance

**The native package misses the performance target.** The light tank test loses roughly a quarter of stock throughput. At the lower waterfall, enabling the surface costs substantially more. The uncapped numbers below describe a small offscreen render target. They cannot predict the frame rate at a player's monitor resolution.

[Hardware and runtime](environment.json) · [Package identities](../recovery/launcher.json) · [Water in motion](../motion/README.md) · [Acceptance bands](../../../FLOW-ROADMAP.md#measurement-rules)

## Closed tank and opening gate

[Five matched rounds](gate/summary.jsonl) · [Frame, CPU and GPU samples](gate/samples.jsonl.gz) · [Intervals, worst frames, working sets and phases](gate/paired.txt)

Twenty-five fresh clients, 50 windows, 887,526 frames. Start at noon with 800 eighths of a block on one side of a bedrock partition. Wait 60 ticks. Measure six seconds with the gate closed and another six seconds after removing three blocks. All five active runs kept 800 eighths of water. The receiving side had 150–152 eighths by the end, with some water still crossing the gap. Stock water can create new water during that interval. The still portion is the closer visual match.

| Configuration | Closed FPS | Opening FPS |
| --- | ---: | ---: |
| Distributed stock | 3,645.2 | 3,611.7 |
| Empty native control | 2,718.1 | 2,781.3 |
| Gameplay installed, physics and visuals off | 2,844.5 | 2,863.2 |
| Flow 0.2.0-alpha.1 | 2,741.1 | 2,793.3 |
| Flow 0.1.0-alpha.3 | 2,786.5 | 2,798.1 |

The paired average FPS differences against stock are **−24.74% [−29.03, −20.44]** and **−22.66% [−26.32, −19.00]**. Integrated server p95 tick times averaged 0.92 and 0.98 ms. Both exceed the allowed relative change. During opening the p99 frame time also regressed. Neither 1% low comparison establishes equivalence. Resident working set averaged 527.2 MiB at the second query and peak working set averaged 574.8 MiB.

The empty native client also trails stock. Against that control the paired FPS changes are +1.06% ±7.90 and +0.55% ±6.45 percentage points. Neither establishes equivalence. The stock binary and native SDK use different build paths. No single compiler, allocator or linking choice is established as the cause. The [earlier control](../../uncapped.md#empty-native-control) is separate.

## Lower waterfall

[Five matched rounds](cove/summary.jsonl) · [Frame, CPU and GPU samples](cove/samples.jsonl.gz) · [Full breakdown](cove/paired.txt)

Thirty fresh clients, 60 windows, 936,890 frames. Each launches the same [world](../world.json). The eye is at (8.5, 65, 18.5), looking at (0.5, 67.5, −9.5), with noon light, the HUD hidden and Auto quality. After loading, wait 100 ticks, measure six seconds of clear weather, request rain, wait 120 ticks and measure six seconds of rain. The harness names the latter window `storm`. It requests rain without thunder.

| Configuration | Clear FPS | Rain FPS | Clear p95 tick ms | Rain p95 tick ms |
| --- | ---: | ---: | ---: | ---: |
| Distributed stock | 4,693.5 | 3,193.3 | 1.12 | 1.38 |
| Empty native control | 3,589.3 | 2,927.1 | 1.50 | 1.68 |
| Disabled | 3,489.7 | 2,843.4 | 2.40 | 2.60 |
| Simulation with stock graphics | 3,484.0 | 2,848.3 | 3.16 | 3.58 |
| Simulation with unshaded water geometry | 1,161.1 | 944.5 | 3.02 | 3.46 |
| Full Flow | 1,138.6 | 915.5 | 2.94 | 3.38 |

Full Flow trails distributed stock by **75.74% [74.93, 76.55]** in clear weather and **71.33% [69.86, 72.79]** in rain. The stock world has no spring at this cliff. This is the cost a player would see when adding the full feature under these conditions. In both windows all four acceptance metrics regressed. Mean working set reached 584.8 MiB with a mean peak of 602.6 MiB.

To isolate what changed, keep Flow's water simulation active. The unshaded geometry adds **575 µs [551, 598]** and **709 µs [666, 751]** per frame to the simulation-only mode. Switching from unshaded to full optics adds an estimated 17 and 34 µs per frame respectively, with both intervals including zero. In the clear window the CPU preparation phase averages 0.076 ms for simulation only, 0.546 ms with geometry and 0.568 ms with optics. The first optimization target is preparing and submitting the mesh. Server costs remain a separate issue. Turning off effects alone is insufficient.

The active trials advanced the fall, increased the rain and impact counters and reported zero balance error. In full Flow the spring delivered 885 units per step over 372–374 steps per trial. The shore's cumulative payload counter increased by an average 1,903 KiB per full trial across both windows and the transition. This is an integrated client/server payload count. It excludes transport overhead and cannot predict internet bandwidth.

## Reproduce

Use Windows x86-64, the [tested Horizon nightly](https://github.com/horizon-rust/horizon/releases/tag/nightly-2026-12-30-66610a2), the official SDK and the [native setup](../../../FLOW-GUIDE.md#native-gameplay). The benchmarks ran offscreen on one i9-11900K and RTX 3090. Each game used a fresh home, below-normal priority, affinity mask `0x3c`, two Rayon threads, Vulkan, a four-chunk view, 960 × 540, no audio and no capture. The immediate presentation mode and observed rates confirm uncapped output. The same clients and the same resource install were reused across trials. Windows could reuse its file cache between processes. Cold boots remain untested. Startup time is separate in each record.

Build the [empty client](control/src/lib.rs) from the [three reviewed files](control/) with the same launcher command as the gameplay mod in a separate instance. Its native manifest hash starts with `7ed8092a`. It registers no listeners. The gameplay archive digest starts with `e157a83f` and the launcher source digest starts with `a79abd95`. The latter identifies the extracted native project.

The harness rotates the starting condition each round and stops the previous process before launching the next. Point the environment variables below to the stock game, the launcher-built native clients, Horizon's control tool, prepared resources and the matching world archive. Use new local destinations. The [previous native release](https://github.com/TheApple05/Flow/releases/tag/v0.1.0-alpha.3) is needed only for the tank test.

```powershell
$common = @("--stock", $env:STOCK, "--mod", $env:FLOW, "--control", $env:EMPTY,
            "--ctl", $env:CTL, "--resources", $env:RESOURCES, "--count", 5, "--seconds", 6, "--raw")
python tools/flow_perf.py @common --baseline $env:PREVIOUS --root gate-run
python tools/flow_perf.py @common --showcase $env:COVE --split --root cove-run
```

To check the published samples from the repository root, use Python 3.11 or later.

```powershell
foreach ($scene in "gate", "cove") {
    $p = "flow-proof/cove/timings/$scene"
    python tools/flow_samples.py "$p/summary.jsonl" --read "$p/samples.jsonl.gz"
    python tools/flow_report.py --breakdown "$p/summary.jsonl"
}
```

Each comparison pairs the five trial numbers. The report uses the mean of five percentage changes with a two-sided 95% Student t interval, four degrees of freedom. Acceptance requires the **entire interval** within ±1% average FPS and ±3% for 1% low FPS, p99 frame time and p95 tick time separately. The server query samples the most recent 100 completed ticks after a timer. It counts only if at least 105 game ticks elapsed. Individual server tick series are unavailable. CPU and GPU timers can overlap. Phase means and paired microseconds help locate work. No single phase identifies the responsible function.

## Portable worker stop

On 1 January 2027, the fifth active gate run with the public 0.2.0-alpha.1 WebAssembly package stopped during world setup. The fourth round and earlier active runs completed with 800 units. The original 13 completed clients include four stock, five disabled and four active. The fifth stock client had not launched when the runner stopped. This series cannot establish equivalence.

Horizon reported `Worker, depth 1, active epoch budget 100`. Its diagnostic names a 100 ms thread CPU budget or a wall-clock backstop. The trace enters the [water section renderer](https://github.com/TheApple05/Flow/blob/fbe2a9f2eabe15f980e92adfbdee8b9a528ac098/flow/src/terrain.rs) through wasm function 3105 and reads a block state through 8041. A worker visits all 4,096 positions in each section even on dry land. The trace identifies where the interruption occurred, but it does not distinguish between the two limits. Prefer the **native** release for now. Preserve this failure alongside any repeat.

### Completed portable runs

[All 15 completed clients](portable/summary.jsonl) · [552,842 frames in 30 windows](portable/samples.jsonl.gz) · [Intervals, working sets and phase breakdown](portable/paired.txt)

We repeated just the interrupted fifth active trial and the remaining fifth stock trial, in that order. Both finished. The first four rounds and fifth disabled trial are unchanged. **One of six active launches failed.** These measurements describe the five successful launches. The replacement pair ran later, so the fifth comparison with disabled mode spans two sessions. It cannot establish reliability or equivalence.

The same unmodified `66610a2` executable ran all three modes. We loaded the WebAssembly package with SHA-256 `46386f0db8e91c590f348df00cf36de987e1063696b96e203d07dc99a2640460` for the two mod conditions. Use the gate procedure above with `--wasm PATH_TO_PORTABLE_HMOD --seconds 6 --raw`. The five active runs retained 800 units. Stock and disabled water reached 911 after opening. Bidirectional comparisons during the opening therefore include different water behavior.

| Scene and package | Mean FPS | Paired difference vs stock with 95% interval | p99 frame, ms | p95 server tick, ms |
| --- | ---: | ---: | ---: | ---: |
| Closed, stock | 3,550 | Reference | 0.573 | 0.64 |
| Closed, disabled | 3,091 | −12.93% [−15.29, −10.57] | 0.659 | 2.22 |
| Closed, active | 2,770 | −22.04% [−26.97, −17.12] | 0.797 | 2.56 |
| Opening, stock | 3,436 | Reference | 0.772 | 0.72 |
| Opening, disabled | 3,032 | −11.28% [−20.85, −1.72] | 0.697 | 2.12 |
| Opening, active | 2,548 | −25.57% [−32.17, −18.96] | 1.389 | 5.14 |

**The portable build missed the target.** With the gate closed, CPU frame preparation took 0.053 ms in stock, 0.087 ms disabled and 0.108 ms active. The active client's average peak working set was 699 MiB versus 580 MiB in stock. The disabled case also regressed with the same executable. Profile extension callbacks and block queries as well as the solver. A native compiler difference alone cannot explain this result.

Further checks include a complete run on the revised terrain worker, larger resolutions, cold starts, other presets and devices, a dedicated server, network traffic, interaction latency, travel and sustained storms. Keep missed frames and visibly missing work in the comparison. Artificially capping FPS cannot establish parity.

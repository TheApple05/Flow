# Uncapped performance

**The zero-loss target failed on this scene.** [Raw samples](alpha2-uncapped.jsonl) · [Driver](../tools/flow_perf.py) · [Report generator](../tools/flow_report.py) · [Criteria](performance.md)

The mod is the publicly released alpha 2, commit `bdc937fb9f1c56653301c9f7257956afba901e05`. Both launcher versions use nightly 66610a2. The stock distribution and native SDK can have different compilation settings.

| Scene | Mode | Mean FPS ± sample SD | Mean 1% low | Mean p99 ms | Worst frame ms |
| --- | --- | ---: | ---: | ---: | ---: |
| Closed | Stock | 3,423 ± 68 | 1,050 | 0.650 | 4.70 |
| Closed | Disabled | 2,595 ± 144 | 756 | 0.981 | 11.13 |
| Closed | Flow | 2,487 ± 101 | 764 | 0.982 | 5.95 |
| Gate opening | Stock | 3,410 ± 161 | 1,034 | 0.663 | 10.73 |
| Gate opening | Disabled | 2,595 ± 83 | 806 | 0.872 | 8.02 |
| Gate opening | Flow | 2,540 ± 97 | 797 | 0.937 | 6.98 |

Compared with stock, paired changes in average FPS were −27.37% closed (95% t interval −29.97 to −24.76%) and −25.47% opening (−28.38 to −22.55%). The installed but disabled runs averaged −24.17% and −23.80%. Much of the difference remains with both simulation and local effects switched off. These offscreen throughputs describe one light workload. They do not predict the same percentages or FPS in a full world.

Five fresh processes per mode, rotating order, 960×540 Vulkan, 4 chunks, seed 42, 4 logical processors, offscreen RTX 3090, frame limit 260 (unlimited) and VSync off. Each process measured six seconds closed and six opening. All modes began with 800 eighths. Flow retained 800 in every trial. The stock and disabled block levels summed to 911 in each opening sample. The water diverges as intended, so the open-gate workload includes both fluid behavior and renderer cost. The closed tank is the cleaner comparison. Results do not establish server tick latency, traffic or memory equivalence.

Run on Windows with prepared local Horizon resources, using separate disposable game folders. The parent process had below-normal priority and processor affinity mask 60. Use the same affinity for all trials. Run `python tools/flow_perf.py --stock BASE_EXE --mod NATIVE_EXE --ctl HORIZON_CTL --resources RESOURCES --root NEW_DIRECTORY --count 5` then `python tools/flow_report.py NEW_DIRECTORY/summary.jsonl`. Stop at a safe boundary by creating a file named `stop` inside the output directory.

## Empty native control

[Ten additional runs](native-control.jsonl) alternate an empty native mod and [alpha 3](https://github.com/TheApple05/Flow/commit/9ffbf73da5a8fd80e6f331f3a1ffd60838d2b879) with the same camera, allocation, workload and settings. Stock numbers come from the preceding series, so comparisons against stock are across sessions. The water totals were 911 for the empty mod and 800 for Flow in every opening run.

| Scene | Mode | Mean FPS ± sample SD | Mean 1% low | Mean p99 ms | Worst frame ms |
| --- | --- | ---: | ---: | ---: | ---: |
| Closed | Empty native | 2,614 ± 77 | 897 | 0.836 | 5.01 |
| Closed | Alpha 3 | 2,572 ± 112 | 847 | 0.891 | 6.96 |
| Opening | Empty native | 2,658 ± 65 | 942 | 0.811 | 5.15 |
| Opening | Alpha 3 | 2,574 ± 58 | 868 | 0.863 | 3.17 |

Alpha 3 reuses surface calculations and groups compatible bed geometry. Mean throughput was 1.6% below the empty native mod closed and 3.2% below it opening. Compared to the previous stock means, alpha 3 remained 24.9% and 24.5% slower. Even the empty mod was 23.6% and 22.1% slower. These small samples don't establish a reliable gain over alpha 2. To isolate the remaining gap we need equivalent engine binaries and build settings with and without native loading.


Stock release and mod-SDK code generation differ. See [the pinned profile](https://github.com/horizon-rust/horizon/blob/66610a21ef0f07dd79a9c333f58d96a10c3b4186/Cargo.toml#L205-L225) and [SDK compiler settings](https://github.com/horizon-rust/horizon/blob/66610a21ef0f07dd79a9c333f58d96a10c3b4186/tools/prebuilt_game.py#L568-L630). The [Windows nightly job](https://github.com/horizon-rust/horizon/actions/runs/52800822426/job/163441901660) used a tuned build. [The SDK is excluded from this optimization](https://github.com/horizon-rust/horizon/blob/66610a21ef0f07dd79a9c333f58d96a10c3b4186/docs/tuned-build.md). It also uses the [system heap on Windows](https://github.com/horizon-rust/horizon/blob/66610a21ef0f07dd79a9c333f58d96a10c3b4186/tools/prebuilt_game.py#L294-L307). The [launcher only builds the mod](https://github.com/horizon-rust/horizon/blob/66610a21ef0f07dd79a9c333f58d96a10c3b4186/launcher/src/cli.rs#L896-L899). The native runtime, dynamic linking and build profile are potential causes. This experiment cannot apportion the difference among them.

To reproduce, create an empty folder outside the mod. Copy only the two manifests from the alpha 3 candidate. Set the package name to `mod-flow-control`, mod ID to `flow_control`, display name to `Flow Control` and description to `Empty native load control for Flow frame comparisons`. Put just this in `src/lib.rs`.

```rust
use mod_api::Hooks;
#[derive(Default)]
struct Empty;
#[mod_api::horizon_mod]
impl Hooks for Empty {}
```

Build with the same launcher and version. The control contains no terrain, physics, shader or listener implementation. Pass its launcher-built executable to `--mod` with `--empty` and use `--single flow` for the active candidate. Run both with the same root, supply `--start N` and `--count 1` for N = 1 through 5, alternating the order. Retain both summary files. To use the generator with two logs, pass the alpha 2 file first and the control log second. The latter replaces the earlier Flow rows for the same trial numbers.

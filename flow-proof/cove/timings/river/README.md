# Where Cascade Cove spends frame time

**Alpha.26 misses the stock target.** Five paired comparisons put throughput 67.46% below stock in clear weather and 58.93% below it in rain. Preparing and drawing the water accounts for most of the difference. Compared with alpha.11, the newer build had higher mean FPS in both windows, but both 95% intervals include zero.

[Trial summaries](summary.jsonl) · [Statistics](paired.txt) · [738,957 raw frames](samples.jsonl.gz) · [Measurement rules](../../../../FLOW-ROADMAP.md#measurement-rules)

## Six views from the same spot

The links show **separate untimed setup captures**. The diagnostic removes optical shading and changes some secondary effects. It keeps the moving surface. Simulation with style off keeps water updates and omits Flow's water drawing. These comparisons help locate costs. Neither mode has the visual fidelity of the full renderer.

| Setup | Clear FPS | Rain FPS | Prepare clear µs | Prepare rain µs | Peak working set MiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| [Stock Horizon](stock.png) | 3810 | 2607 | 60 | 153 | 598.3 |
| [Alpha.26 paused and style off](disabled.png) | 3076 | 2481 | 88 | 142 | 606.7 |
| [Alpha.26 simulation with style off](simulation.png) | 3100 | 2516 | 86 | 140 | 614.5 |
| [Alpha.26 geometry diagnostic](geometry.png) | 1416 | 1171 | 370 | 467 | 606.7 |
| [Alpha.26 Smooth](flow.png) | 1234 | 1061 | 457 | 542 | 608.2 |
| [Alpha.11 Smooth](baseline.png) | 1157 | 1001 | 482 | 573 | 608.2 |

Each number is a mean over five fresh launches per configuration. In clear weather, enabling the geometry diagnostic over the active simulation added 386 µs per frame (95% interval 333 to 439 µs), followed by 102 µs with full optics (54 to 150 µs). In rain the corresponding increases were 458 µs (402 to 515 µs) and 89 µs (53 to 125 µs). CPU and GPU work overlap. The renderer's prepare time includes work outside the mod. Use the [native phase measurements](../mesh.md#measuring-render-preparation-in-play) to subdivide that cost.

| Paired FPS change | Clear, 95% interval | Rain, 95% interval |
| --- | ---: | ---: |
| Stock to alpha.26 | −67.46% [−70.56, −64.36] | −58.93% [−65.37, −52.50] |
| Alpha.11 to alpha.26 | +6.84% [−0.59, +14.26] | +6.06% [−1.96, +14.07] |
| Disabled to simulation only | +0.82% [−5.53, +7.17] | +1.69% [−8.52, +11.90] |
| Simulation to geometry | −54.31% [−57.40, −51.22] | −53.42% [−56.53, −50.31] |
| Geometry to full optics | −12.64% [−18.38, −6.90] | −9.38% [−12.86, −5.90] |

The simulation-only intervals also exceed the ±1% equivalence band. The native mod build path differs from stock even when disabled. This series compares the player's stock download with the native builds and does not isolate the loader. The [earlier empty control](../README.md) used a different Horizon version.

## Spikes, ticks and water

| Measure | Stock clear | Flow clear | Stock rain | Flow rain |
| --- | ---: | ---: | ---: | ---: |
| 1% low FPS | 1,103 | 500 | 807 | 420 |
| p99 frame, ms | 0.62 | 1.71 | 0.99 | 2.09 |
| p95 server tick, ms | 1.16 | 3.42 | 1.64 | 4.04 |

Each full alpha.26 trial advanced 372–374 supply steps with zero reported volume error, 1,872–1,882 additional impacts and about 1,998 KiB replicated on average between readings. This includes setup between windows and live queries. See the statistics for worst frames, spread and paired changes. These small uncapped offscreen views cannot predict full-resolution play, other devices or dedicated-server performance.

## Repeat the comparison

Use unmodified Horizon `0632bb989214233e82dcd837950a521c15d97d02` with the native launcher. The mod API is pinned to `66610a21ef0f07dd79a9c333f58d96a10c3b4186`. The exact packaged source hashes are in the summaries.

* [Alpha.11](https://github.com/TheApple05/Flow/commit/628699d80a7aa65122f643ea0f9d7b08e04ec1d2) supplies the baseline.
* [Alpha.26](https://github.com/TheApple05/Flow/commit/a57eccc4f7c9f3b65f22f41203a9cc9193071fef) supplies the other native modes and the [trial script](https://github.com/TheApple05/Flow/blob/a57eccc4f7c9f3b65f22f41203a9cc9193071fef/tools/flow_perf.py).
* Use the [released map](https://github.com/TheApple05/Flow/releases/download/v0.2.0-alpha.1/CascadeCove.zip), the [same machine settings](../environment.json), Auto, Smooth and four chunks. All 30 launches reported 40 sections at 960 × 540 with 100% resolution scale, dynamic scaling off, Vulkan and immediate presentation. Each run starts from the same world, noon, clear weather and camera. Warm up for 100 ticks after setup. Measure six seconds clear, switch to rain, wait 120 ticks and measure six more seconds.
* Pass `--showcase CascadeCove.zip --baseline PATH_TO_ALPHA11_CLIENT --split --raw --seconds 6 --count 5` alongside `--stock`, `--mod`, `--ctl`, `--resources` and a fresh `--root`. The recorded run used one round per quiet reservation with `--count 1 --start N` for N from 1 to 5. Rotation advances one mode per round. Five rounds cannot balance every order across six modes.
* From this directory run `python ../../../../tools/flow_samples.py summary.jsonl --read samples.jsonl.gz` and `python ../../../../tools/flow_report.py --breakdown summary.jsonl`. The comparison pairs the same launch number and uses a two-sided Student interval with four degrees of freedom.

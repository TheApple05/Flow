# Ripples in moving shallows

[Roadmap](../../../FLOW-ROADMAP.md) · [Previous run](../alpha64/README.md) · [Source](https://github.com/TheApple05/Flow/tree/6bd41d273d933d8c0b082d9036d5eda9c26fd277/flow) · [Horizon revisions](../upstream.md)

At the lagoon the sloping highlights in [the earlier Smooth view](../alpha64/lagoon-smooth-auto.png) form regular bands. At the creek the surface barely catches the light. Both locations draw with the [ordinary water shader](https://github.com/TheApple05/Flow/blob/6bd41d273d933d8c0b082d9036d5eda9c26fd277/flow/assets/flow/shaders/pipeline/inland.wgsl). The separate shader named `lagoon.wgsl` draws the simulated shore in the central Cove.

## What changed

The client already estimates the current from differences in height between connected water cells. A flat river can still be calm under a tree. The new shader gets both signed components of that current along with the skylight in the existing buffer. It blends the neighboring flow at an edge. Waves travelling in opposite directions keep their own phases as the current changes. Those small waves affect the reflected light. The server still determines the amount of water and how it moves.

The [clear shallows study](https://github.com/tuzuminami/symplect3d/blob/965b58fdc5f9a11b504c71fb19c48c7b47b3b346/examples/clear_water.rs) combines slopes from several directions. Its [caustics](https://github.com/tuzuminami/symplect3d/blob/965b58fdc5f9a11b504c71fb19c48c7b47b3b346/src/caustics.rs) trace refracted sunlight down to the bed. Flow keeps its existing approximation for light on the floor. For surface reflections, four crossing wave trains bend with the broader motion. Their speeds follow the [gravity wave dispersion relation](https://developer.nvidia.com/gpugems/gpugems/part-i-natural-effects/chapter-1-effective-water-simulation-physical-models). The shortest train fades as the pixel footprint grows. Integer wave counts preserve the 256-block coordinate wrap. Using the actual surface position for the fractional part keeps the packed material flags from making small ripples jump.

Mirror Lake uses a different path. Each 4 × 4 group now stores the highest obstacle in its enclosing 8 × 8 area and 16 × 16 chunk in two spare values. A rising reflection ray crosses the largest square that lies entirely below it. The detailed check still visits a column if even a single leaf or fence post could intersect the ray. The buffer size and the far limit stay the same.

## Verification

[All 337 regular tests](tests.txt) passed with warnings treated as errors. The profiler runs separately. Naga validated the composed shader and emitted 51,584 bytes of SPIR-V. The [archive comparison](packages.json) checked the contents against source tree `ac5e1a43ea961ffd7c9384a8b1006db4c4e50e3f`. The public API layouts still match [alpha.64](../alpha64/packages.json).

| Native archive | Source files | Bytes | SHA-256 |
| --- | ---: | ---: | --- |
| [Flow](flow.json) | 85 | 497,299 | `b8c5bfc0c72740fd1813b01c0f5c23d47ab27298ff99d550440ab1caec7e97c3` |
| [Flow Visuals](visuals.json) | 24 | 168,194 | `e006c3a0dc9434073ce5643a69f087982d8853b202ff9851af3144815197bc73` |

The [unmodified Windows launcher](install.json) compiled both the full client and dedicated server on 26.4.1 nightly `0632bb9`. The [two optimized libraries](libraries.json) have different binary hashes and share one installed source digest. The launcher reported no omitted mods or trial builds. These receipts show what was installed. Each live check verifies the library hashes before opening the world.

## Lagoon comparison

**Keep alpha.64 as the visual reference.** Look to the left of the foreground in [alpha.64](../alpha64/lagoon-smooth-auto.png) and [alpha.65](lagoon-smooth-auto.png). The parallel highlights receded, but the new slope field took most of the short, bright facets with them. The angular change in depth in the middle of the pool stands out. The [old creek](alpha64-creek-realistic-high.png) and the [new creek](creek-realistic-high.png) still read as transparent blocks around the mossy stone. The [Cove surf](crest-smooth.png) uses its own surface and still has a rising lip.

| View at −85, 67, 83 | Alpha.64 detail | Alpha.65 detail | Strongest direction, before → after |
| --- | ---: | ---: | ---: |
| Smooth Auto | [6.99](../alpha64/lagoon-smooth-auto.png) | [1.75](lagoon-smooth-auto.png) | 24.19% → 40.98% |
| Smooth High | [4.87](alpha64-lagoon-smooth-high.png) | [1.78](lagoon-smooth-high.png) | 27.93% → 39.53% |
| Realistic High | [6.95](alpha64-lagoon-realistic-high.png) | [2.02](lagoon-realistic-high.png) | 23.17% → 40.76% |

The [previous route](../alpha64/coast.json) and [current route](coast.json) face −76, 62, 71. Both reached 508 inland cells for Auto and 686 for the other two views. These are individual live frames. Phase and rendering time can change between visits. The measurements describe the pictures, with no claim about the motion between frames.

To reproduce the measurements, take three 192 × 128 crops at y = 389, starting at x = 122, 416 and 710 in each 1024 × 576 PNG. Convert 8-bit RGB to brightness using weights (0.2126, 0.7152, 0.0722). Subtract the mean and multiply by the outer product of two Hann windows. Sum squared magnitudes of the unscaled 2-D FFT at frequencies from 1/24 to 1/5 cycles per pixel. Detail is the square root of this sum divided by the pixel count and the sum of squared window weights, with both divisions inside the root. For direction, fold angles modulo 180°, group energy into 36 equal bins from 0°, and report the largest fraction in three consecutive bins with wraparound. Use the median across the crops for each measure.

## Five returns and a changing bank

The [26 Cove frames](coast.json) cover the falls, channel, crest, estuary and underwater window. Returning to Smooth restored the initial quad count at all five positions (2,293, 2,408, 2,388, 2,233 and 2,244 respectively). This checks geometry counts. Wave phase can still change. The supply advanced 28 steps after each resume. On step 1,189 the saved total was 14,205,222 units, including 91,907 airborne. Starting storage of 13,070,336 plus 1,052,265 from the spring and 10,756,025 entering from sea, less 10,673,404 leaving, gives exactly that total.

The [first lake frame](lake-smooth-auto.png) had only 56 of 81 reflection tiles. There is still a patch of sky where part of the cliff belongs. With all tiles present, a 7 × 7 wall of red concrete [appeared in the reflection](lake-marker.png) and [disappeared after removal](lake-cleared.png). Mean green in the reflected patch at x = 473…536, y = 300…335 went from [99.0](lake-realistic-high.png) to 64.3 and back to 96.7. The adjacent bank at x = 570…623 stayed within 0.5 levels across those shots.

Repeat with [the capture tool](../../../tools/flow_coast_views.py) using the [Cove world](../world.json), `--study --inland --lake-edit` and the stock launcher client with the hashes above. The separate Visuals archive passed its source checks. Its native guest run was canceled after the lagoon regression.

## The village dam

[Two local clients and the dedicated server](dedicated.json) completed two open and close cycles. The two downstream readings agreed at every sample, in sequence 165, 298, 777 and 872. Each server reading totaled 4,488 units. After reconnecting and restarting, the boat and the active dam were present and shore accounting still balanced. The unoccupied boat reached 6.48 blocks downstream and turned 4.97° at most. This leaves occupied steering and paddle contact open.

On the [first opening](sluice-1-near.png) the two views drew 20 and 30 spill faces. Neither had spill faces [after closure](sluice-4-far.png). The [second opening](sluice-3-near.png) shows the problem at the edge of the gravel. The thin sheet ends at a sharp rectangle above the grass. The first boat frame already has this issue. Neither opening restored the previous solid white square.

To repeat on an isolated server, use [the two-client runner](../../../tools/flow_loopback.py) with the same archive and stock resources, `--permissions --graphs --panel --dam-boat` and the same showcase ZIP. The result measures local server agreement at these samples. It does not cover a wide-area network.

## Timing Mirror Lake

Both active clients reported 81 tiles, 142 inland faces and 189 rendered sections. The spring advanced 488 steps in alpha.65 and 487 in alpha.64, with zero water error. Compare the opposite cliff, the trees and the dock in the settled [alpha.64](lake/baseline.png) and [alpha.65](lake/flow.png) images. An initial gap remains visible during loading.

[Summary](lake/summary.jsonl) · [193,196 frame samples](lake/samples.jsonl.gz) · [Backup transfer checks](lake/background.json) · [Empty mod install](lake/control.json) · [Empty mod source](../timings/control)

| Scene | Client | FPS | vs stock | 1% low | p99 ms | CPU µs | GPU µs | Tick p95 ms |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Clear | [Empty native](lake/empty.png) | 2850.9 | -23.12% | 872.6 | 0.833 | 301.9 | 108.7 | 2.0 |
| Clear | [Alpha.65 disabled](lake/disabled.png) | 2745.0 | -25.98% | 603.0 | 1.082 | 315.4 | 107.0 | 2.6 |
| Clear | [Alpha.65](lake/flow.png) | 2263.7 | -38.96% | 594.8 | 1.290 | 386.4 | 193.9 | 2.3 |
| Clear | [Alpha.64](lake/baseline.png) | 2253.5 | -39.23% | 525.4 | 1.243 | 391.5 | 206.4 | 2.9 |
| Clear | [Stock](lake/stock.png) | 3708.5 | — | 1109.5 | 0.605 | 226.2 | 107.6 | 1.4 |
| Rain | [Empty native](lake/empty.png) | 2236.6 | -1.33% | 548.9 | 1.182 | 397.4 | 146.3 | 2.7 |
| Rain | [Alpha.65 disabled](lake/disabled.png) | 2291.7 | 1.10% | 561.9 | 1.185 | 391.9 | 146.1 | 2.7 |
| Rain | [Alpha.65](lake/flow.png) | 1801.2 | -20.54% | 423.7 | 1.655 | 501.7 | 224.5 | 2.9 |
| Rain | [Alpha.64](lake/baseline.png) | 1730.3 | -23.67% | 224.1 | 2.351 | 525.5 | 234.2 | 3.2 |
| Rain | [Stock](lake/stock.png) | 2266.8 | — | 484.8 | 1.247 | 397.0 | 146.7 | 2.9 |

Against alpha.64, mean GPU time fell by 12.5 µs in clear weather and 9.6 µs in rain. Mean FPS changed by +0.45% and +4.09%. The clear p99 got worse by 0.047 ms. This warrants retaining the lake change for further comparison. The stock FPS goal remains open.

In clear weather even the empty native client used 75.6 µs more CPU time per frame than stock. Preparation and rendering accounted for about 34 and 35 µs of the difference. In rain the CPU difference between empty and stock fell below 1 µs. This single pass cannot separate the effect of launching a native build from order and background variation. Active Flow used another 86.9 µs of GPU time above disabled Flow in clear weather and 78.5 µs in rain.

### Reproduction

The [timing script](https://github.com/TheApple05/Flow/blob/60028e902533be6d3a9aea918c1b898caaa17f73/tools/flow_perf.py) started one client at a time in an exclusive slot on the RTX 3090, driver 616.92, Vulkan Immediate, 960 × 540, 100% fixed scale, no MSAA, Smooth Auto, seven chunks. The camera was at (17, 201, −165) looking toward (1, 196, −138). Each process rendered eight seconds clear and eight seconds in rain. Each link in the table opens that client's clear view. The measurements cover a single rotation on one Windows machine. Five rotations, longer sessions and other hardware remain open.

Use the unmodified nightly `0632bb9` with its stock client, resources and control utility. Install each archive through the regular native launcher, including the [baseline](../alpha64/install.json). Supply the client paths separately to reproduce rotation two.

```sh
python tools/flow_perf.py --stock STOCK_CLIENT --mod ALPHA65_CLIENT --control EMPTY_CLIENT --baseline ALPHA64_CLIENT --ctl HORIZON_CTL --resources RESOURCE_DIR --showcase CascadeCove.zip --root EMPTY_OUTPUT_DIR --lake --seconds 8 --start 2 --count 1 --raw
python tools/flow_samples.py flow-proof/cove/alpha65/lake/summary.jsonl --read flow-proof/cove/alpha65/lake/samples.jsonl.gz
```

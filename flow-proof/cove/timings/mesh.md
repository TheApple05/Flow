# CPU time to rebuild the moving water

[Before](https://github.com/TheApple05/Flow/commit/5e7f0268fb61f147d1d72adeaf8a6b66ed0d78bf) · [Reuse shared edges and corners](https://github.com/TheApple05/Flow/commit/83a55620e84aff194b4efcd187b4b2ccd7955b07) · [Five paired runs](mesh.json)

The optimized mesh builder took **36–48% less CPU time** on three fixed pairs of snapshots from Cascade Cove. The same release compiler and stock `66610a2` SDK built both test executables with optimization level 3 and two code generation units. On the Windows test machine I alternated the two executables on a quiet PC with one test thread. The benchmark uses a monotonic elapsed timer around 512 assemblies. This includes only the CPU mesh work. Gameplay FPS, GPU time, server ticks and the later camera culling change need their own measurements.

| Solver step | Scene | Before, µs | After, µs | Mean paired change ± 95% half-width | Checked quads |
| ---: | --- | ---: | ---: | ---: | ---: |
| 225 | Shelf placed | 390.3 | 204.2 | −47.50% ± 4.43 pp | 97,657 |
| 408 | Diverted flow | 444.3 | 283.3 | −36.21% ± 6.32 pp | 120,870 |
| 480 | Shelf removed | 445.8 | 236.1 | −46.73% ± 2.22 pp | 110,006 |

[The fixture](https://github.com/TheApple05/Flow/blob/83a55620e84aff194b4efcd187b4b2ccd7955b07/flow/src/shore/view.rs) advances the solver 480 steps. The shelf occupies a box from step 225 through 410. Each step must balance water. At each sampling point, the fixture interpolates the previous and current snapshot at 17 fractions, in each of three styles. Across all ten invocations at that point the aggregate quad count and ordered geometry digest matched. The timed portion uses Smooth with optics enabled. The check does not compare fragment colors.

Build both revisions using the same SDK as the [test instructions](../../../FLOW-GUIDE.md#rebuild). Run each optimized test binary with `--ignored --nocapture --test-threads 1 profile_water_mesh`. Use the same five pairs, switching order between rounds. In the raw data candidate 0 is the earlier code. For each step calculate `100 × (after / before − 1)` per pair and average those five changes. Multiply the sample standard deviation of the changes by `2.776445 / √5` for the 95% half-width in percentage points.

The [native frame and tick trials](README.md) still miss Flow's performance target. The first public Cove build predates this change.

## Reuse of the shelf layout

The [second comparison](shelf.json) isolates layout reuse between [alpha.5](https://github.com/TheApple05/Flow/commit/3c411640d69467a0be4adba2bd98896103130b21) and [alpha.6](https://github.com/TheApple05/Flow/commit/09454aa2f0fe93938654660012db2ab071ea6265). Five alternating pairs ran on one logical CPU with no competing build or renderer. Each timing averages 512 Smooth assemblies. A background backup service was permitted. Use this run to identify promising cases, especially given the wide intervals outside step 408.

| Step | Original µs | Rebuild each frame | Rebuild every eighth frame | Already cached |
| --- | ---: | ---: | ---: | ---: |
| 225 | 219.86 | +4.60 ± 8.09% | +6.37 ± 13.35% | +2.91 ± 9.06% |
| 408 | 269.63 | −11.40 ± 11.59% | −21.74 ± 4.12% | −23.23 ± 5.14% |
| 480 | 245.13 | +3.80 ± 6.88% | −4.67 ± 20.68% | −5.75 ± 21.95% |

Percentages compare paired CPU time using the same 95% calculation above. Only the step 408 reuse intervals exclude zero. Counts and digests matched across all ten runs at each step, including positions, UVs, colors and sheet boundaries in the three styles. The three cases total 97,657, 120,870 and 110,006 quads respectively across 51 poses per case. The test ends before validation, upload, scene depth reads and shading. It cannot establish a change in FPS.

## Measuring render preparation in play

On a native client, run `/flowstyle profile start` in the world. Wait for 240 frames, then read `/flowstyle profile`. Leaving the level clears the capture. The portable runtime lacks a clock for these intervals. The counter stays off until explicitly started.

The readings are CPU microseconds per observed frame. `held` counts assemblies at the end of interpolation. `grid` covers the liquid samples, rising bubbles and corner solver. `surface` covers cells, ice, wet patches and caustic receivers. `sea` covers the extension and crests. `shelves`, `fall` and `bank` cover perched water, falling sheets with spray, and bubbles with damp banks. `prepare` covers the lighting field and external seams when that shader is available. `submit` includes the host calls to draw the surfaces. `spray` covers drift and atmospheric effects after submission. `inland` and `lens` cover the separate after-level passes.

The [timing tool](../../../tools/flow_perf.py) accepts `--profile --single flow --showcase CascadeCove.zip` alongside the usual client, resource and output arguments. Each of five conditions has five separate windows. Keep these readings separate from frame-rate trials. They include instrumentation overhead, omit parts of the host and cannot measure GPU time.

## Alpha.28 shelf reuse

The [alpha.27](https://github.com/TheApple05/Flow/commit/c12e52f3209de6ae90639f8332e4fc9569fb81ee) and [alpha.28](https://github.com/TheApple05/Flow/commit/1d51c93261c86170cb7abe0fbbd0558d99fc0ff0) native SDK builds passed [five alternating pairs](shelf28.json). Each run included 512 Smooth assemblies per scene and refresh policy. The three geometry counts remained 97,657, 120,870 and 110,006. The corresponding digests matched at all refresh intervals.

| Step | Refresh every frame | Refresh every eighth frame | Reuse |
| --- | ---: | ---: | ---: |
| 225 | −19.94 ± 8.17% | −33.32 ± 14.86% | −33.15 ± 19.06% |
| 408 | −17.75 ± 25.72% | −24.57 ± 19.84% | −29.54 ± 10.51% |
| 480 | −23.60 ± 16.32% | −30.43 ± 13.22% | −32.58 ± 14.81% |

Negative changes mean less CPU time. The margins are 95% half-widths in percentage points calculated over the five pairs. With reuse, the means fell from 251 to 160, 230 to 159 and 260 to 170 µs. Rebuilding every frame at step 408 remains inconclusive. These measurements exclude client validation, draw submission, transfer and shaders. [Full game results through alpha.26](river/README.md) still miss the target.

## Lighting and color packing

The Windows native test binary for alpha.31 contains two calls to `roundf` inside `Material::packed` for the weather and sun code. Alpha.46 computes that code once per draw. For colors, each channel is nonnegative after clamping. Doubling gives an exact half-step index before truncation. Add one to the integer and shift it right once. This rounds a tie upward and keeps the representable value immediately below a tie on its original side.

The [renderer tests](../../../flow/src/shore/view.rs) compare the previous packing rule at the half steps and adjacent floats, all 65,536 sampled input levels, signed motion and exceptional inputs. The next comparison uses the alpha.45 mesh as its baseline. Require equal counts and geometry digests across all samples before assessing speed. No frame-rate improvement has been established for this change.

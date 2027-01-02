# Cascade Cove · alpha.53 boat test

[Watercraft goal](../../../Flow.md#16-boats-and-larger-vessels) · [Open work](../../../FLOW-ROADMAP.md#next-playable-goal) · [Previous crossing](../alpha52/README.md#a-measured-pulse-near-the-ledge)

A passenger should be able to paddle across a shallow wave without falling through the water. This test isolates the passenger from the earlier capsize, where the final position of the recovered boat varied.

## Build

[Source 909418b](https://github.com/TheApple05/Flow/tree/909418b20df0400e461ab37062d2d82d435e5aba/flow) · Flow tree `004050ecacf2a0ed1bf1ae7737be15eff7b6790c` · Horizon SDK `66610a21ef0f07dd79a9c333f58d96a10c3b4186`

[303 tests passed](unit.txt). The separate timing benchmark was skipped. The four new checks cover a cell boundary, overlapping hulls at a shoal, restoring the last eighth after reload and allowing an unsupported or capsized hull to sink.

| Archive | Bytes | Source files | SHA-256 |
| --- | ---: | ---: | --- |
| [Flow](check.json) | 453,672 | 83 | `bfc4aa7ad331b6566a058a4199f72cb25884699d68bc9bafaab2b273f2ccb50f` |
| [Flow Visuals](visuals.json) | 139,343 | 23 | `a0942ff956f826e57951039a7522fd603e1e5efbfa886a9a2b278d35a786e775` |

[Archive checks](packages.json) covered every source file, the generated API usage manifest and all six gameplay wire layouts. The layouts match [alpha.52](../alpha52/packages.json). Only the gameplay package participates in this test.

The [stock launcher](install.json) built a client in 75 seconds and exported the dedicated server in 82 seconds using its prebuilt Horizon runtime `0632bb989214233e82dcd837950a521c15d97d02`. Both listed the single mod Flow 0.2.0-alpha.53 with installed source hash `3b905a86c36f29a4621db9d4af4f4c49a4ee610c78a7b215d7a46e87429ca7dd`. Neither build omitted a mod or used trial mode. The archive checksums above identify the packages, while the launcher hashes the extracted source.

## Crossing the shallow ledge

Use the same [driver test](https://github.com/TheApple05/Flow/blob/909418b20df0400e461ab37062d2d82d435e5aba/tools/flow_boats.py#L281) with `--boats --driver-crest` on a fresh copy of [Cascade Cove](https://github.com/TheApple05/Flow/releases/download/v0.2.0-alpha.50/CascadeCove.zip). The two builds use the same test code. A command seats the driver in a half-loaded chest boat at (1.63306, 62.85, 11.62678). After settling, add 1,280 units to each of 49 columns at the original landing. Do not steer during the pulse.

For each observation the passenger's client supplies the water levels and the second client supplies the server position. The samples are sequential. Drift and server tick differences mean the boat can encounter different columns. Check the path as well as the final rider count. The 62,720 added units must all be accounted for. The steering check uses forward and right input without a second mount.

## First launch

[The first alpha.53 start](unmatched-start.json) failed before the pulse. The driver was seated with 50% cargo, an empty bilge and four wet stations. The keel settled at Y 62.299. The test requires 62.38 < Y < 62.8. All nine columns under the hull held six eighths at Y 62. The highest water contact was 0.194 blocks below the rail.

| Before launching the boat | [Alpha.52](../alpha52/driver-crest.json) | [Alpha.53](unmatched-start.json) |
| --- | ---: | ---: |
| Solver step | 372 | 357 |
| Spring input in units of 1/4096 block | 199,125 | 187,620 |
| Water in the ledger | 13,141,137 | 13,348,869 |
| Balance error | 0 | 0 |

The spring ran for 13 fewer steps in the second run. Ocean inflow and outflow also differed. The first run cannot tell us if the change keeps the passenger in the boat through the wave.

The [revised test](../../../tools/flow_boats.py) freezes the server before the second client connects. It stops swell at step 215, closes the sea at 220, stops the waterfall at 225 and checks the ledger at 372. Only setup is stepped. The occupied hull, measured pulse and paddle check run at normal speed. Both builds must pass the original starting height test for a direct comparison. An out-of-range launch now records the response before reporting the failure.

## Why six eighths could persist

After the clients left, the [step 446 save](footprint.json) still accounted for all 13,348,869 units and the empty bilge. At all nine positions in the sampled footprint, the top water block still held six eighths in the collision projection. Converting only the saved liquid to height gives Y 62.956 to 63.261. The lowest of these columns could support seven eighths. The [alpha.52 save](../alpha52/footprint.json) came from a different path after the pulse. Compare its levels only with the last reading of that run.

The stock client divides a free surface's [level by nine](https://github.com/horizon-rust/horizon/blob/0632bb989214233e82dcd837950a521c15d97d02/crates/horizon-client/src/game/entities/boats/mod.rs#L177-L191) when computing contact. With [stock buoyancy](https://github.com/horizon-rust/horizon/blob/0632bb989214233e82dcd837950a521c15d97d02/crates/horizon-client/src/game/entities/boats/mod.rs#L419-L446) in still water, neglecting other forces, the downward acceleration of 0.04 balances the lift at a draft of 0.65 × 9/16 blocks. Six ninths minus that draft gives a resting Y of 62.301, close to the observed 62.299. The rail can admit seven ninths there. Flow normally ignores a change of one eighth to keep a small ripple from repeatedly replacing a block.

The [regression](../../../flow/src/shore/rail.rs) supplies the nine saved masses and the measured hull position. In the original projection the first cell stayed at six. The corrected projection lets a supported driver's contact rise by one eighth under the rail, then admits another level where liquid permits. All three isolated projection tests passed after this change. The test derives the second boat height from the same still-water formula. A live crossing is still required.

To inspect an independent copy of the stopped save, pass `--footprint -1 10 1 12` to [the water checker](../../../tools/flow_water_check.py). The liquid-only height excludes transient hull displacement. The projection is never added to the stored total.

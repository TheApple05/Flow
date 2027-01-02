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

## Crossing the shallow ledge

Use the same [driver test](https://github.com/TheApple05/Flow/blob/909418b20df0400e461ab37062d2d82d435e5aba/tools/flow_boats.py#L281) with `--boats --driver-crest` on a fresh copy of [Cascade Cove](https://github.com/TheApple05/Flow/releases/download/v0.2.0-alpha.50/CascadeCove.zip). The two builds use the same test code. A command seats the driver in a half-loaded chest boat at (1.63306, 62.85, 11.62678). After settling, add 1,280 units to each of 49 columns at the original landing. Do not steer during the pulse.

For each observation the passenger's client supplies the water levels and the second client supplies the server position. The samples are sequential. Drift and server tick differences mean the boat can encounter different columns. Check the path as well as the final rider count. The 62,720 added units must all be accounted for. The steering check uses forward and right input without a second mount.

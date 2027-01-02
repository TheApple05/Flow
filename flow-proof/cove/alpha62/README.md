# Reflections beyond the dock

[Roadmap](../../../FLOW-ROADMAP.md) · [Prior captures](../alpha61/README.md) · [Candidate source](https://github.com/TheApple05/Flow/commit/1d92a84bdc1d53daec267f8ea805aae72adc05bb) · [Current public download](https://github.com/TheApple05/Flow/releases/tag/v0.2.0-alpha.60)

The [high setting at Mirror Lake](../alpha61/lake-realistic-high.png) put the far bank outside the 16-block surface. The large blue area showed the bed, with very little reflection from the cliffs or trees.

## What changes

- The nearby surface still carries motion and contacts. A sufficiently large, deep and level body of inland water can also use the client’s loaded terrain. Only a matching exposed source can draw the distant sheet. This adds no water and requests no chunks from the server.
- The [client journal](https://github.com/horizon-rust/horizon/blob/0632bb989214233e82dcd837950a521c15d97d02/crates/horizon-mod-vocab/src/host/client_view.rs#L348-L359) reports changed, loaded and unloaded chunks. The client samples at most one 16 × 16 chunk per tick in a nine by nine window. It can take several seconds for the far bank to appear. The shader skips a four by four square only if the whole square lies below the reflected ray.
- The shader approximates the bank from surface heights, map colours and canopy heights. It cannot recover the back of an overhang, moving entities or individual leaf shapes from those columns. Low and Potato keep the simpler path.
- The exposed water face uses the original 16 coverage choices with more rows between the light at the surface and the darker bed. Multiplication in the upper tint ramp now happens before narrowing to eight bits.
- The section and the live overlay use the same level for partial water blocks. Stale spill hints still have to pass the water, kind and open-side checks.

## Checks and captures

The [first run](https://github.com/TheApple05/Flow/commit/58852563167d163e00d9ae2453b7f1f2028f9093) had 332 passing tests and a failure in the new canopy test. Its setup placed two solid columns while it expected only one. [Keeping the water under the overhanging leaves](https://github.com/TheApple05/Flow/commit/1d92a84bdc1d53daec267f8ea805aae72adc05bb) fixed the fixture. The original assertion still requires 255 wet columns and the heights of both objects. All [333 regular tests](tests.txt) passed. The mesh profiling tool runs separately.

The composed inland shader passed Naga validation at 41,040 bytes of SPIR-V. The test crate passed a metadata check against SDK `66610a21ef0f07dd79a9c333f58d96a10c3b4186`.

The [camera run](coast.json) held five server states for 26 images. Each return to Smooth restored the same submitted quad count. The spring resumed after each hold. Returning to the Cove from the [lake](lake-smooth-auto.png), [creek](creek-smooth-auto.png) and [lagoon](lagoon-smooth-auto.png) left zero water error. The save contained 13,970,659 units at step 1,177. A matching count alone cannot detect missing material or a visible seam.

## Where the lake broke

| [Realistic · High](lake-realistic-high.png) | [49 blocks added](lake-marker.png) | [49 blocks removed](lake-cleared.png) |
| --- | --- | --- |
| ![First corner of the reflection](lake-realistic-high.png) | ![Wall and its dark reflection](lake-marker.png) | ![Visible line across the lake](lake-cleared.png) |
| 3 tiles | 38 tiles | 68 tiles |

The first [Smooth frame](lake-smooth-auto.png) looked almost identical to [alpha.61](../alpha61/lake-smooth-auto.png). Only one tile was ready. While server time was frozen the client only added a tile on a settings change. The opposite bank was still incomplete when the comparison ended. The test then placed a red concrete wall in empty space, saw its dark silhouette below the waterline and confirmed that all 49 blocks returned to air. The changed chunks went behind the remaining terrain work. A sharp line replaced the reflected wall. The water looked broken, so the build did not advance to timed measurements or release.

## At the dam and in the tank

[Two clients on a dedicated server](dedicated.json) operated the village dam and restarted the save. Their first open-gate samples reported 147 and 165 downstream units on different ticks. Both saw partial water in all five upper columns, with air immediately beyond them. The [near](sluice-1-near.png) and [far](sluice-1-far.png) views submitted 18 and 26 spill faces across 14 and 23 exposed cells, respectively. [Alpha.61](../alpha61/dedicated.json) submitted five faces per view. A cell can have multiple open sides. A [bright square](sluice-3-near.png) remains on the gravel edge. The boat travelled 7.8125 blocks downstream and the reloaded shore reported zero error.

In the [client-only run](client-only.json) the stock host kept all 800 units through five local changes. Opening the gate produced 128 wet cells, 25 downstream. In the [old tank](../alpha61/visuals-guest-1-smooth.png), the median RGB across columns 186–225 changed by at least three levels in one channel at rows 280, 289, 298, 306 and 307. The [new face](visuals-guest-1-smooth.png) had no jump that large between rows 272 and 310. The join at row 311 remains visible.

## Standalone archives

The [source comparison](packages.json) matched the gameplay and client-only packages to [1d92a84](https://github.com/TheApple05/Flow/commit/1d92a84bdc1d53daec267f8ea805aae72adc05bb). All six public layouts match [alpha.61](../alpha61/packages.json). The first run with the incorrect test stopped before packaging.

| Native archive | Source files | Bytes | SHA-256 |
| --- | ---: | ---: | --- |
| [Flow](flow.json) | 85 | 491,947 | `fb837dc8d1441be1e241eabab609102704f2467fa56764fec7c6d41ca996f067` |
| [Flow Visuals](visuals.json) | 24 | 162,843 | `aef9452c4971ff49d68e0501292f705fc67245b7e5b62cda0edf2777f5c823f7` |

Flow tree `f0c7f9706f419bdb6d0cbe29aabc6bdfe6b54771` · [Horizon revisions](../upstream.md)

The [unmodified launcher](install.json) installed the full archive and built both native targets on Windows with Rust 1.99.1. The [client and dedicated server](libraries.json) used the same installed source digest, with no trial builds or excluded modules. A separate [Flow Visuals client](standalone-visuals.json) is for the host that runs without Flow. These records establish which binaries were selected for the gameplay checks.

# From the guide to the riverbed

[Launcher packages](../recovery/launcher.json) · [World recipe](../world.json) · [Server test](../recovery/README.md) · [Roadmap](../../../FLOW-ROADMAP.md)

We installed the native gameplay mod `e157a83f2d80e84bb40bdaa3e1205c25c4f66d14161e4209b0936fce8781ff33` with the public launcher. The installed Windows client on Horizon 26.4.1 nightly `66610a2` opened a fresh copy of Cascade Cove. This was a functional run with Vulkan at 1024 × 576, seven chunks, 24 FPS cap and audio off. Keep it separate from timed and audio runs.

| Looking up the cliff | In-game guide |
| --- | --- |
| ![Full height of the main fall](cliffs.png) | ![The guide with eight choices and two tabs](home.png) |

The [guide test](tour.json) opened the local settings, reached the nine destinations, left spectator mode, played the cinematic and benchmark routes and restored the original position and game mode after each. The client started in [Smooth with Auto quality](surface.json).

## What actually moved

| Intervention | Observation |
| --- | --- |
| [Rain, swimmer and bucket](contacts.json) | Rain entered the ledger and water reached the soil. The swimmer displaced water and received impulses. Dipping the held bucket took 256 units. Pouring it back restored the edit total. |
| [Block the fall](contacts.json) | A stone shelf from (−5, 124, −10) through (5, 125, −2) raised the impact by 63.44 blocks. All 99 cells directly above it collected a total of 79,455 units of freshwater. After removal, all 99 were dry and the impact returned to the lower pool. |
| [Discharge and vortex](springs.json) | A trickle and three larger flows delivered exactly 312, 4,320, 12,800 and 70,800 units over their recorded intervals. Stopping a vortex in a closed basin left the water accounts unchanged. |
| [Open and close each gate twice](gates.json) | The village held 4,488 eighths and the laboratory 800. Both downstream reaches gained water. The independent client scan checked solid blocks outside the gate too. |
| [Warm silt in a sealed pool](plume.json) | At (0, 63, 11) suspended silt fell from 0.876 to 0.276 over 213 steps and temperature fell from 34.96 °C to 32.86 °C. The closed water total stayed at 13,713,770. |
| [Clean shutdown](stop.json) | The independent save reader reconciled step 6,975. Starting with 13,070,336 units, add 5,491,152 supplied, 25,242 rain and 52,934,658 incoming, then subtract 57,721,882 outgoing. The result is 13,799,506 stored, including airborne and retained water. |

The shore uses 4,096 units per block. The gates use eight. The [first contact check failed](global-check.json) because it required every ledge in the entire shore to be dry, including 41 already wet before construction. We kept that run, restored the tide and spring and repeated the intervention. The [revised check](../../../tools/flow_contacts.py) measures all three water counts in the exact layer before, during and after construction. The [independent save reader](../../../tools/flow_water_check.py) also found zero units in that layer at shutdown, while 126 other cells carried 4,830 units.

## Inspect the surface

The cameras use the same positions with optics on and off. The water advanced between visits. These stills show which shapes survive removing the shading, without implying a frame-synchronous replay.

| Smooth | Optics off |
| --- | --- |
| ![Water reaching the pool](pool.png) | ![Surface and falling sheet without optics](plain.png) |
| ![View from the foreshore](surf.png) | ![Same foreshore with optics disabled](plain-surf.png) |

| Across the rocks | Looking up from below |
| --- | --- |
| ![Whitewater at the rocks](rocks.png) | ![Surface against the cliff from the submerged camera](below.png) |

The rocks still expose an angular white patch on the right and a horizontal edge cuts through the foot of the fall. From below, squared water faces remain around submerged plants. Revisit these views after changes to foam, waterlogged terrain and sheet geometry.

To reproduce on a fresh disposable copy, use the Horizon control socket with [the guide](../../../tools/flow_visit.py) (`--guide --tours`), [contacts](../../../tools/flow_contacts.py), [spring forcing](../../../tools/flow_forcing.py), [both gates](../../../tools/flow_cove_run.py) (`--gates`) and [the plume](../../../tools/flow_plume.py). Each tool takes `--ctl`, `--socket`, `--out` and `--disposable`. Use a new output file for each. These experiments change the world and the held item.

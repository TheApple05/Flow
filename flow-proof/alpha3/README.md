# Flow alpha 3 tests

[Gameplay source](https://github.com/TheApple05/Flow/commit/403312a2796c0264bc304366f0e7691b93bff6d0) · [52 test results](unit.txt) · [Installation](../../FLOW-GUIDE.md) · [Performance caveats](../uncapped.md)

Stock Windows launcher, native SDK `66610a21ef0f07dd79a9c333f58d96a10c3b4186`, game 26.4.1. The gameplay and visuals distributions share a renderer. Test worlds are disposable. Counts below are eighths of a water block.

## Public download verification

All eight [release assets](https://github.com/TheApple05/Flow/releases/tag/v0.1.0-alpha.3) were downloaded anonymously and matched their staged SHA-256 digests. The two downloaded packages were extracted into different folders. Two fresh launcher instances selected the same optimized groups as the original builds, so these installs reused the compiled native cache. Release revision `c390d4f57993232934afe0ba56fac251f9b4dbcf`. [Results](published.json)

* The gameplay download repeated the survival bucket test. In the dam, the reservoir started at 4,488 units and the flood and gate closure conserved that total. The village held 720, a live boat moved to x = 5.83 and 36 supplied by the spring brought the sum to 4,524. [Rendered frame](download.png).
* In a separate 11 × 7 × 11 full pool, both drops ended at y = 183.65 with float and sink off. With those effects on, the feather rose to 186.47 and iron sank to 180.39. Underwater TNT left no water above the surface with surge off. With surge on, the highest sampled amount above the surface was 65. All 48 samples totaled 6,776. The [controller](../../tools/flow_impact.py) uses the same disposable world arguments as the bucket test. This checks wave motion and density. Explosion knockback, drowning and capsize still need dedicated tests.
* On a copy of the settled pool, the unmodified stock client warned that Flow was missing. It loaded all 6,776 units and reported an unknown command for `/flow status`.
* The client-only download had no gameplay command in single player. Off and realistic modes both read 1,584 units. The shader was available.

## Open the dam

[![Boat crossing the spillway](preview.png)](https://github.com/TheApple05/Flow/releases/download/v0.1.0-alpha.3/Flow-dam.mp4)

[The wide shot](flood-8.png) started with [a full reservoir](closed.png). Eight measurements during the breach retained 4,488 units and all the village solids matched. After closure, 714 were downstream. The first spring reading was 4,520 with 32 supplied. [Wide shot measurements](dam.json)

[The close shot](https://github.com/TheApple05/Flow/releases/download/v0.1.0-alpha.3/Flow-dam.mp4) repeats the test with a camera at (4.8, 76.2, 110.5) aimed at (−0.6, 68.4, 100). The boat went from x = −6.5 to 5.74. The gate closed with 734 units downstream. Timing differs between runs. The clip plays [111 original frames](times.json) at twice the capture speed with repeated frames for constant playback. [Close shot measurements](clip.json)

Run [the dam controller](../../tools/flow_dam.py) with `--ctl PATH --socket ENDPOINT --out NEW_DIR --disposable` on a seed 42 creative test-terrain world. Add `--record` for the clip. The screenshot controller limits the capture rate. These are functional tests, with separate [uncapped performance work](../uncapped.md) on the earlier render candidate.

## Dedicated export and master switch

The release package built a standalone server using the stock launcher. On an isolated copy of the recorded world, loading the dam's four chunks produced 4,616 units with 64 supplied, then 4,696 with 144 supplied. Both imply the saved 4,552. The oak boat remained at (5.74,66,100.11). After two seconds disabled, re-enabling yielded 3,626 with 56 newly supplied. Ordinary Horizon water updates can change the distribution immediately and the simulation counts only the selected volume. The server saved and stopped cleanly. This restart ran without clients. [Two-player checks](../dedicated.md) cover the previous release.

## Bucket, freezing, held water and groundwater

[Results](seasons4.json) · [Controller](../../tools/flow_seasons.py). Same arguments as the dam, with a fresh JSON file for output and a disposable world. Four of nine water blocks froze after changing a warm biome to snowy plains. The final 40 liquid units and 32 in ice sum to the initial 72. Rain charged three units through soil, then a sheltered seep released one and left two. Placing a block in an enclosed pocket retained eight units until the adjacent space opened. Pickup by a survival player changed the water level from eight to zero and the held item from an empty bucket to a full one.

## Natural coast and persistence

The original first-in-first-out queue left the gate holding just two units with none reaching the canal after 84 ticks. There were 121 other tiles queued. The revised queue prioritizes edited and moving tiles for four passes out of five while retaining oldest-first progress. A read that split a server update between the gate and canal initially disagreed by one unit. The [controller](../../tools/flow_coast.py) now reads both in one request and compares the supply ledger on either side.

On a normal seed 42 Overworld, the [natural inlet at (64,62,96)](sea-active.json) delivered 32 units, with eight at the gate and 24 downstream. Closing the gate left 29 downstream, three held at the blocked cell and no further exchange. A second sealed pocket held another eight. With automatic mode left on, [restart](active-resume.json) preserved all 11 held units and 29 in the canal. Opening space released all 11, leaving 32 in the canal and eight in the pocket. With automatic mode switched **off** on a separate run, ordinary water updates changed the canal from 29 to 26 before the next reading. Disabling Flow hands control back to Horizon. Restore backups to undo changes.

Run the controller with `--ctl PATH --socket ENDPOINT --disposable --out NEW_JSON 64 96`. It edits the coast and disables automatic mode at exit. To reproduce the active restart, call its `coast(client, 64, 96)` function directly. After the gate shuts, fill (62,135,93) through (65,137,95) with bedrock, replace (63,136,94) with water and then stone, wait for the 11 held units and save. Restart and replace (64,136,94) and (65,62,96) with air. The active ledger resets on a new server session.

| Local effects off | Smooth |
| --- | --- |
| ![Ordinary shoreline](sea-off.png) | ![Smooth surface](sea-smooth.png) |
| **Voxel** | **Realistic preset** |
| ![Voxel surface](sea-voxel.png) | ![Realistic preset](sea-realistic.png) |
| **Thunderstorm** | **Underwater** |
| ![Storm at the same shore](sea-storm.png) | ![Submerged sand](sea-underwater.png) |

The water still uses the stock translucent surface beneath the local overlay. The sand highlights approximate moving caustics. Full optical refraction, distant surf and the scale of the reference sea remain open.

## Server without Flow

Two gameplay clients were refused by a stock server. A separately built `Flow-Visuals.hmod` client joined that same unmodified Horizon server. The server rejected `/flow status` as unknown. Both views of the 11 × 2 × 9 pool measured 1,584 units. Opening the wall let water flow outside with the pool still full under stock rules.

| Off | Realistic |
| --- | --- |
| ![Server water with effects off](visual-off.png) | ![Client overlay enabled](visual-realistic.png) |

This is a stock Horizon server test. Other server software, latency and compatibility with third-party mods remain unverified.

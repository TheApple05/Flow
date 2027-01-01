# The view from a ridge

[Decision 28](../../Flow.md#28-from-a-rock-pool-to-the-horizon) · [Surveyed water beyond loaded terrain](remote-water.md) · [Close-up cliff test](spillways.md)

A listener near the pool gets the individual drops and secondary pools. Beyond 240 blocks on either horizontal axis, the server now sends a reduced view of the **same water** up to 1,024 blocks from the center on both axes. It also uses that view if the patch is running from a saved terrain survey. At greater distances there is no shore stream. Only players in the same level can receive it.

The [wire format](../../flow/src/shore/ridge.rs) keeps all 1,280 wet or dry decisions, the elevation of each surface, its approximate depth and tile-level velocity, sediment, freshness, foam and ice. The five falling traces keep their lip and last actual airborne point. The server marks any missing steps between points so a break cannot be stitched into one solid sheet. Local contact, underwater color, boat poses and individual secondary drops require the detailed stream. This format has no authority over the server or the save.

At 20 ticks per second, the near stream can send an update every three ticks. The ridge stream sends at most two per second on a steady clock. Each message uses less than 5,600 bytes before transport overhead. One packet serves every eligible distant observer. The payload still costs bandwidth per player. Use matching clients and servers on this development branch.

## Replay with a shelf

We used the [same recorded shore](recovery.txt) from step 3,599 with the stone shelf intact for 180 steps and removed for 60 more. An isolated test ran the solver, packet encoders, decoders and mesh builder. In-memory corner arrays stand in for the render pipeline. The [first pass](ridge-first.txt) kept nearly all 970 top faces. The [second pass](ridge-aligned.txt) aligns neighboring edge midpoints before reducing the mesh. It retains original one-block faces at banks, discontinuities and narrow channels.

| Step | Near bytes | Ridge bytes | Original top faces | Revised top faces |
| ---: | ---: | ---: | ---: | ---: |
| 0 | 17,879 | 4,035 | 964 | 637 |
| 60 | 17,871 | 4,035 | 967 | 655 |
| 120 | 17,911 | 4,035 | 967 | 640 |
| 180 | 17,919 | 4,035 | 967 | 631 |
| 239 | 17,887 | 4,305 | 967 | 655 |

Across 240 steps, 307,200 column checks found exactly one top for each wet column and none for dry ones. All 99,960 edge midpoints of the 24,990 combined faces agreed with both underlying rims to within 0.000011 blocks per axis. The point-in-time tests also cover a one-block stream, an interrupted fall and a boundary between a large face and a small one. These counts cover the managed shore. They exclude network framing, other mods, secondary scenery and world geometry. They measure neither FPS nor GPU time.

## Inspect in Horizon

1. Open a new Cascade Cove on a stock client with Flow, commands, LOD Distance high enough to cover the cliff and no other observers.
2. Run `python tools/flow_cove_run.py --ridge --ctl PATH --socket ENDPOINT --out ridge.json --frames ridge-images --disposable`. Omit `--frames ridge-images` to check counters alone. The route goes from the pool to three elevated positions and returns.
3. `/flowstyle status` reports local, pending, ridge or expired, the last step and submitted quads. `/flow surf` reports cumulative ridge bytes and successful transmissions. A submitted quad can still be hidden behind terrain, fog or other geometry. Inspect the views as well.
4. Repeat with LOD off. With no loaded chunks or retained terrain at the site, the client should withhold the reduced scene. The route above should fail the ridge check under those conditions. No terrain is generated or requested by this check.

Screenshots, motion through the handoff and server load still need a live comparison. Distant rivers, swell, storms, foaming secondary falls and continuous travel to the horizon remain open.

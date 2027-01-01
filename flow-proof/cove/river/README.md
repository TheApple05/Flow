# The river and the rock shelf

[Flow 0.2.0-alpha.2](https://github.com/TheApple05/Flow/tree/97cbad27ca27c46d79d39e2ad0551eded29a0eaf/flow) · [Official nightly](https://github.com/horizon-rust/horizon/commit/b7fad5b4222906033b3a3621924169e9256b1eee) · [Test tools](https://github.com/TheApple05/Flow/tree/f679b42ea21c7cd1e5d9b1d7f413b35ef55d855d/tools) · [Client results](client.json) · [Dedicated results](dedicated.json)

On 1 January 2027 I tested the native Windows development package on the public 0.2.0-alpha.1 [Cascade Cove world](https://github.com/TheApple05/Flow/releases/download/v0.2.0-alpha.1/CascadeCove.zip). The stock launcher built the client and server with the same Flow digest. The offscreen client used 1024 × 576 at 24 FPS and a seven-chunk view. These tests cover appearance, controls and water balance. They do not measure uncapped performance.

## Looking up through the pool

[Before](../native/below.png) · [After](below.png)

![Seagrass and the underside of the waves](below.png)

From `2.5 59 17.5`, looking at `0 63 3`, the blades are visible and the old blue water cubes no longer surround the three foreground plants. Both shots use Smooth at noon. Wave phase and engine revisions differ. The hard patches under the waves still need work. Looking out to sea, the [reflective pool meets a flat blue band](outlet.png). Keep those two cameras in the next comparison.

The dark oak on the right bank appeared suspended in the [first public download check](https://github.com/TheApple05/Flow/blob/1e4798d79f3940591b24c09c55dc02a5e96cdd63/flow-proof/cove/recovery/reinstall.png). The [closer view](tree.png) and block survey show its trunk at `14 67 7` directly on tuff. Stone supports the tuff below.

## Putting a shelf in the waterfall

I filled 198 empty cells between `-5 124 -10` and `5 125 -2` with stone on a disposable copy. The impact moved from the pool to the [top of the shelf](shelf.png). At step 679 Flow counted 92,346 units on ledges. I removed only the new stone. The main impact returned to the pool and the gauge above the removed stone stopped detecting managed water. The thin, separated streams at the edges still look too uniform.

At step 1,883 the independent save reader found 14,031,189 units in the grid, 86,375 in flight and 1,397 on ledges. These sum to 14,118,961. Starting storage plus the waterfall and ocean inflow, less outflow, matches that number exactly. The other ledges remained in the count. This exercise does not imply every film drained.

## Controls

I changed Smooth to Realistic, switched caustics off, exported the preset, reset and imported it. Both values returned. In [Horizon Mod Settings](options.png) I changed the Auto target from 60 to 130, detail radius from 0 to 8 and biome color from on to off. All three values persisted after closing and reopening the panel. The settings screen pauses the world. The test reads widgets while paused and resumes game tick checks after closing it.

## Two clients and a dedicated server

The two independent block reads matched after all eight gate changes, including when the players traded control.

| Site | Open | Close | Reopen | Close again | Total eighths |
| --- | ---: | ---: | ---: | ---: | ---: |
| Village | 165 | 182 | 679 | 693 | 4,488 |
| Lab | 65 | 72 | 165 | 166 | 800 |

The table shows downstream eighths. On reconnect and restart the paired checks found distant simulation steps and a reunion. Both observers identified 109,724 units of freshwater in 63 cells of a raised tray after restart and zero after drainage. The server rejected the demoted guest's control attempt. The guest could still select Voxel locally and resumed control after promotion. See [the runner](../../../tools/flow_cove_server.py) for the separate tray and permission procedures.

The first boat run halted because the headless clients had a hull packet and zero rendered frames. The [corrected launch path](https://github.com/TheApple05/Flow/commit/4ec21a06f159988119afbe3116a113f3e372ced1) renders both clients for the boat test. The paired gate test covers no boat motion.

## Rain, ice and springs

We ran [the weather and storage test](../../../tools/flow_seasons.py) on the same native client in a separate disposable Water world, seed 42. [Raw values](seasons.json) are in eighths of a block. Weather counters belong to each fixture. The water from one trial does not carry into the next.

| Trial | What the player could verify |
| --- | --- |
| Bucket and displacement | An empty cell gained eight units from the bucket, then returned all eight. A blocked cell held eight in reserve and released eight when space reopened. |
| Ice | The tank started warm with 72 liquid units. After cooling, we counted 40 liquid units and four ice blocks worth 32 more. This test stopped before thaw. |
| Rain and drought | One of two soil columns had a roof. With flooding disabled, exposed soil absorbed four units and no water gathered above it. With flooding enabled and absorption turned off, six collected on top. The ten accepted units matched the two stores. Drought drew one from the four underground, leaving three. |
| Seep and protected spring | The seep drew two from three stored underground. In a different tank the spring kept running after its reserve reached zero. Its last 16 steps added exactly 16. After removal we independently counted all 52 in the blocks. |

These are short, controlled changes of weather and temperature. Long catchments, a full seasonal cycle and slow recharge in unloaded terrain need separate trials.

## Block openings

[Eleven trials](apertures.json) used a middle block between a donor and an outlet. [The test](../../../tools/flow_apertures.py) read each block state again after water moved. All barriers retained their shape, and the donor plus outlet matched the server total in every trial.

| Barrier | Starting units | Units reaching the outlet |
| --- | ---: | ---: |
| Solid stone | 8 | 0 |
| Lower slab filled to the lip | 4 | 0 |
| Lower slab overtopped, dry or waterlogged | 8 | 4 in each case |
| Fence | 8 | 4 |
| East-facing stairs, then north-facing stairs | 8 | 0, then 4 |
| Vertical trapdoor across the path, then along it | 8 | 0, then 4 |
| Closed horizontal trapdoor, then open | 8 | 0, then 8 |

The waterlogged slab retained its original water. Only free water in the two measured cells counted toward transport. This checks directional permeability of the selected shapes. It leaves water storage inside arbitrary partial blocks open.


## Two springs feeding the same pool

[Flow 4791743](https://github.com/TheApple05/Flow/commit/479174388b761b406867ddf7be7ddb86a09dc91c) ran in [an unmodified 0632bb9 client](inland-4791743.json). [The valley](../../../tools/flow_tributaries.py) contains two ledges at Y 229 and 226, two falls and a shared pool at Y 218. The stock water had time to settle before inspection. This trial uses constructed terrain.

[Preview](tributaries.json) found a single body containing 457 eighths of a block and proposed both supplies. Comparing every block before and after confirmed that preview left the valley intact. Inserting a piston invalidated that preview. A fresh inspection warned about redstone and still refused automatic conversion. Removing the piston and reviewing both supplies allowed both to run.

| Interval | Springs | Steps | Stored at start | Stored at end | Added |
| --- | ---: | ---: | ---: | ---: | ---: |
| Upper spring removed | 1 | 25 | 487 | 537 | 50 |
| [Reopened world](tributaries-reopen.json) | 1 | 25 | 563 | 613 | 50 |
| Lower spring removed | 0 | 21 | 615 | 615 | 0 |

The lower feed at (12, 226, 0) kept its rate of two eighths per step across a full client restart. With both springs removed, 457 original eighths plus 158 supplied eighths equaled 615 in the server ledger and in an independent sum of the live blocks. Neither the pool nor the moving water over the drops became a new spring.

## Walking out of water

[The first shallow walk](waders-stall.json) started with 2,379,776 units of water. Standing in the pool transferred six units to clothing. Holding the forward key from X −5.5 for at least 120 ticks left the player in block X −4, short of the test's X 1 target. The test stopped before it could verify the bank, armor or swimming. [The comparison](../../../tools/flow_waders.py) uses `--measure` for four walks with the same pool, comparing drag on, off, off and on. It records position, impulses and strides.

[Four subsequent walks](waders-drag.json) used a one-block-deep lane with currents, tide, rain, waves and equipment load off. The player held forward for six ten-tick samples. With drag on, X advanced 0.891 and 1.131 blocks, with two strides each. With drag off, the middle walks reached 4.854 and 5.075 blocks with ten strides each. The server sent 17 and 21 pushes in the drag trials. Several client samples show negative X velocity while walking forward. All four walks conserved 2,379,776 units. The movement test remains open.

## Empty sections and a school of six

Both packages used the same [0.2.0-alpha.4 source](install-9427297.json) on Horizon `0632bb9`. The [terrain run](../../../tools/flow_terrain.py) filled one cell, filled a 9 × 9 tank, switched to stock water and back, travelled 512 blocks and returned. The [habitat run](../../../tools/flow_habitat.py) cut and replaced a plant, compared fish with responses disabled, then disturbed the surface.

| Windows run | Terrain checks | Dry sections skipped¹ | Returning pool | Rooted plants | Fish turns, control → splash | Wakes | Final volume |
| --- | ---: | ---: | ---: | --- | --- | ---: | ---: |
| [Native](terrain-native.json) · [School](school-native.json) | 8/8 | 4,801 | 648 eighths | 21 → 20 → 21 | 0 → 6 | 129 | 3,551,232 |
| [Portable](terrain-portable.json) · [School](school-portable.json) | 8/8 | 4,756 | 648 eighths | 21 → 20 → 21 | 0 → 6 | 138 | 3,551,232 |

¹ These are cumulative calls that skipped the water scan. Rebuilding the same dry section counts again. Both runs had zero unknown columns on return and zero final volume error. The samples end on different ticks. Compare state and conservation here. Frame cost requires a separate paired test.

**Visual defect** · [Stock view](pool-stock_view.png) · [Flow on return](pool-returned.png). Looking down into this one-block pool should reveal the sandstone. Instead, the opaque surface hides the floor, and a straight seam divides the local shader from the rest of the water. The eight checks cover invalidation, water inventory and render calls. They missed this defect.

## The cliff seen from under the water

[First camera log](coast-4791743.json) · [Revised camera log](coast-3c41164.json) · [Client and server](install-3c41164.json) · [Portable build](../portable-3c41164.json)

We took the same 15 views on two fresh copies of the public Cascade Cove world. Both native builds used unmodified Horizon `0632bb9`, Windows, Vulkan, 1024 × 576, seven chunks and a 24 FPS cap. The camera coordinates and weather commands match. The simulation continued, so individual waves and lighting phases differ. Every sample reported zero water error. Between the first and last cameras, the spring supplied 885 units per step over 955 steps on 0.2.0-alpha.3 and 939 on 0.2.0-alpha.5. See the save at the end of each log for water on shelves, in flight and in the pool.

| Smooth, High at noon | 0.2.0-alpha.3 | 0.2.0-alpha.5 |
| --- | --- | --- |
| Looking up at the cliffs | [Dark angular faces](before-window.png) | [Sky and rippling edge](after-window.png) |
| Facing the bed and plants | [Hard patches under the waves](before-below.png) | [Wider reflected detail](after-below.png) |
| Facing the sea | [Bright line near the outlet](before-crest.png) | [Distant blue band and visible bed](after-crest.png) |
| From the bank | [Curtain](before-curtain.png) | [Curtain and overflow](after-curtain.png) |

![Cliffs and canopy visible from below the rippled surface](after-window.png)

The dark polygons above the swimmer have receded. The view is still too uniformly turquoise at shallow angles. A [sharp boundary toward the sea](after-estuary.png) remains. Test the next terrain material there as well as in the shallow test tank.

The [low side view](inside-stone.png) was invalid on both versions. Both saved worlds contain stone at the spectator's eye in block (−5, 63, 12). That explains the view through the terrain. Keep those frames out of comparisons of the waterline. The [capture tool](../../../tools/flow_take.py) now checks the eye volume before recording. Revisit the waterline at (1.5, 61.42, 16.5) looking toward (1, 64, −8).

## Who owns the ice

The [winter test](../../../tools/flow_thaw.py) started with one decorative ice block and eight full water cells on the native .5 build. In the [snowy plains](freeze.json), five cells froze. The 24 remaining liquid units plus 40 frozen units accounted for the original 64 eighths. We replaced one of those ice blocks with stone, then placed decorative ice there. This removed eight units from Flow's care.

[After reopening](thaw.json), the four naturally frozen blocks still held 32 units. Warm conditions alone left them intact while the freeze control was off. With it back on, 32 units thawed and the tank reached 56 liquid units. Both decorative blocks survived. A later reading confirmed that nothing thawed twice.

## Water beyond the view distance

The [native .4 client](https://github.com/TheApple05/Flow/tree/9427297b6d14be1af695c5f8a80eac7876c7be9b/flow) ran three fresh copies of the released world with seven chunks of normal terrain.

| Route | Measured result | Failure |
| --- | --- | --- |
| [Loaded shelf](resident36.json) | The water struck a new shelf 63.26 blocks above the datum. Taking it out returned the impact to −0.18. All readings balanced. | The overhead survey was incomplete at step 1,173, before the second save. |
| [Leave the shelf](away36.json) | The wave hit the same shelf at 63.26. | At step 225 the map was incomplete. The test stopped before departure. |
| [Ridge](ridge36.json) | The client drew 632 quads at Z 236 and 648 at Z 259. Distant updates continued through step 781 on the client. | At Z 340 none of twelve observations showed a draw. A live water packet alone cannot show whether the mountain is visible. |

![Cascade Cove at Z 259, with the waterfall still attached to the upper cliff](edge36.png)

[Per-block collision updates](https://github.com/TheApple05/Flow/commit/22cd28dc01d7b37574ebb08e66f65f0c0f89f0cc) preserve the survey through known changes, keep unknown chunks pending and sample both sides of the notch at the top of the waterfall. The next [expedition](../../../tools/flow_expedition.py) records terrain heights and active tiles, with a screenshot even if coverage fails. The three-day comparison still needs a passing short round trip.

## Passengers and leaves

The [.8 native client and server](../launcher-1bff0fd.json) shared a mod digest on Horizon `0632bb9`. The [SDK suite](../unit-1bff0fd.txt) passed 219 tests. The separate profile was excluded. [Both package checks](../packages-1bff0fd.json) matched their sources.

In the [two-player boat run](restart-boat.json), adding four stacks of iron blocks changed draft from 177 to 229 mm. Boarding increased it to 278 mm. Both clients loaded the replacement hull. With the server frozen, two reads returned step 535. The slow wave advanced 6, 12, 18 and 24 ticks from there. It added 212,992 units. The chest boat held 3,072 at shutdown and after reloading. Turning off flooding returned the water without changing the total.

The second wave delivered the same volume over four steps. The passenger was off the boat 72 ticks later, but the hull reported 5° of roll and was upright. This fails the capsize check and leaves boarding prevention and manual recovery untested. [The revised route](../../../tools/flow_boats.py) samples the next 20 steps in pairs to locate the transition.

In the [managed pool](drift38.json) there were zero local tracers before planting, 26 under the canopy and 26 after a splash. Reducing density to 10% left three. Disabling the effect or choosing Potato removed them all. Storage stayed at 3,551,232 units. The [ordinary test](plain38.json) counted six in the bare view. The camera sampled beyond the 32-column platform and the counter covers its entire field. [The isolated test](../../../tools/flow_drift.py) covers the whole field and clears pre-existing tracers before measuring.

## Water over different beds

The [alpha.11 source](https://github.com/TheApple05/Flow/tree/628699d80a7aa65122f643ea0f9d7b08e04ec1d2/flow) adds a translucent atlas palette for shallow water, light from disturbed salt water, dawn fog and rising vapor and counters for each protected site. The [SDK run](../unit-628699d.txt) passed 230 tests with one separate profile. [Flow and Visuals](../packages-628699d.json) matched their sources. The [stock launcher](../launcher-628699d.json) built a client and dedicated engine with the same gameplay source digest on `0632bb9`. Verify exposed and shaded stone, nighttime disturbance, steam, shelter and the film over ordinary water in the game.

The [mixed-world test](../../../tools/flow_neighbours.py) puts a two-block flume against a 98-block detailed pond. An open slot on the boundary must remain dry. Repeat the volume, ownership and inlet checks after a restart. The [implementation](https://github.com/TheApple05/Flow/commit/da7a809dc0628312a2adc3be67fe15433cf27507) reserves the shore's vertical range during frontier growth, load and displacement. The same horizontal location can still carry a stream above that range.

## Shallow water and atmosphere on alpha.11

In the [ordinary pool](bed41.json), the same 648 eighths covered [sandstone](sandstone41.png), [black concrete](concrete41.png) and [sandstone again](restored41.png) across a trip of 512 blocks. Flow registered the translucent atlas. The dark floor lowered average brightness by 107.10 near the camera and 98.56 at the back. Replacing it restored the back reading to 151.89. Turning rendering off and back on preserved the amount. The near surface still needs clearer reflections, more consistent ripples and a visible waterline against the rim.

The [closed pool](twilight41.json) kept all 3,551,232 units from step 60 to 459. At [dawn](dawn41.png) eight patches carried low mist and [turning mist off](disabled41.png) removed them. No patches remained at noon. Heating the water produced seven [rising plumes](thermal41.png) and Potato suppressed them. Steam here describes the appearance at the surface. This check disables evaporation.

**The nighttime disturbance failed.** The [splash](disturbed41.png) brightened visibly, yet the count of emitting cells went from 182 to 171 and then 214 [after five seconds](rest41.png). Neither fresh water nor the disabled effect showed emission. Alpha.11 kept exciting older foam. The [new response](https://github.com/TheApple05/Flow/commit/b4cd0348ced29b10a93c5d8ca8cc248f50a2d784) uses acceleration and new aeration, with a closed-pool regression using the real simulation and packet encoding. [Latz Laboratory](https://latzlab.ucsd.edu/bioluminescence/dinoflagellates/dinoflagellate-bioluminescence/) describes brief flashes triggered by mechanical stress. Flow approximates the combined light in a whole block. Its threshold and fade are game parameters. Repeat the nighttime run before accepting the change.

## Keep the well running

[Six modes](modes41.json) · [Reopened world](modes41-reopened.json) · [Reproduce](../../../tools/flow_modes.py)

On the native alpha.11 client, the survey recognized a well, wheat and farmland, a soul-sand elevator, a powered piston and a fountain. Each attempt to adopt an uncertain build left the blocks unchanged. We kept all five under Horizon's normal rules and applied each mode to a separate basin in the same save.

| What we changed | What we observed |
| --- | --- |
| Visual Only, then Vanilla Enhanced | Regional physics read disabled. The server refused a new regional spring in both modes. |
| Balanced, Realistic and Simulation | The basin reported three distinct combinations of physical effects. |
| Custom after Simulation | It preserved the last combination. All five protections were still present on reopening the save. |
| Remove one source by command in every mode | The four-block well returned to 32 eighths each time. The server counted 48 eighths removed externally and 48 supplied by the well. |
| Restart the game and remove one more | Both counters resumed from 48 and reached 56. Net water remained zero. |

The crop, six bubble-column cells, extended piston and fountain water survived every switch. This tests the observed blocks. It does not test crop growth over a season, piston timing or the full range of builds in users' old saves.

## Through the pool floor

[Portable package and stock client digests](portable41-build.json) · [Portable observations](portable41.json) · [Native observations](bed41.json)

The same floor swap on the portable alpha.11 build passed all eleven checks. The well and this pool are separate tests. This pool contained 648 eighths before and after leaving it behind. The change in average brightness from sandstone to black concrete was 107.24 near the camera and 98.53 farther back. Native measured 107.10 and 98.56. This is one completed portable run. The earlier WebAssembly time limit remains a release risk.

In the [earlier estuary](after-estuary.png), the edge at lower left hid the bed. In the [new estuary](estuary41.png), the floor remains visible across that edge. The [view out to sea](crest41.png) shows a lighter strip beyond the rock. There is still an abrupt change in the reflections. At the [base of the curtain](curtain41.png), foam catches on the steps but some edges look square and too bright. The [low camera](waterline41.png) looks up at the surface from below. It does not establish a convincing split view.

The [fifteen-camera run](coast41.json) covered 983 steps. The spring delivered 885 units per step. No command added or removed water. The rain counter rose before the Voxel views, so these are independent observations. The [comparison](../../../tools/flow_coast_views.py) now requests longer clear weather. Use `--matched` for the separate held-packet test.

## When a boat hits the bottom

The [two-player trace](broadside43.json) from alpha.8 explains why we have kept capsize open. After a real server restart, four rapid charges supplied 212,992 units. In six independent entity reads over twenty steps the chest boat stayed at Y 60 with zero velocity. The helm rolled between −14° and +15°. The observer still had the boat at each of eleven readings. Recovering a dry center is useful, but does not explain this failure.

On [Horizon 0632bb9](https://github.com/horizon-rust/horizon/blob/0632bb989214233e82dcd837950a521c15d97d02/crates/horizon-client/src/game/entities/boats/mod.rs#L392-L449), a fully submerged boat under still water receives gravity of −0.04 and a buoyancy term of about +0.00062 before damping. Flow capped the lift impulse at +0.034. That could not raise an unoccupied boat off the floor. A [guest-driven boat](https://github.com/horizon-rust/horizon/blob/0632bb989214233e82dcd837950a521c15d97d02/crates/horizon-client/src/game/entities/boats/mod.rs#L714-L731) also loses the server's cached velocity. A server reading of zero alone does not establish how far the rider moved.

The [updated test](../../../tools/flow_boats.py) places the empty hull at the measured bottom berth after checking the cargo and bailing. It must rise under its own buoyancy before the next boarding test. The new impulse fades with vertical speed and switches smoothly back to the original near-surface response. The dedicated replay must separately verify the actual height, inversion, ejection and empty-hand recovery.

## A walk with and without resistance

[Official SDK checks](../unit-fa40636.txt) · [Packages](../packages-fa40636.json) · [Launcher installations](../launcher-fa40636.json) · [Four walks](walk-comparison44.json) · [Exit and armor](footsteps44.json)

On alpha.14 the client and dedicated build of Horizon 0632bb9 recorded the same Flow source digest. The SDK suite passed 235 tests with one excluded profile. The following play checks used the integrated server.

| Resistance | Forward distance in blocks | Elapsed ticks |
| --- | ---: | ---: |
| On | 4.579 | 70 |
| Off | 5.102 | 71 |
| Off | 5.047 | 71 |
| On | 4.634 | 71 |

The mean forward speed with drag was 91.42% of the mean without it. No server push was observed. The earlier stalled walk did not recur. In a separate run, the walker emerged, took 13 strides, shed five drops and left a print. The last carried water returned to the pool ledger. On dry ground both movement coefficients fell to zero. In water, iron armor increased the measured displaced volume from about 253 to 299 liters. Switching the effects off cleared carried water. All 2,379,776 units remained accounted for. Repeat with a remote swimmer before declaring multiplayer prediction verified.

In the [ordinary water control](plain43.json) the wider bare area eliminated the six stray leaves. With a canopy it reached 26, as did the [detailed shore](drift43.json). Both showed three at reduced density and none with drifting detail off or on Potato. These earlier runs use the alpha.8 package.

## Returning to the cove

Two short runs on stock 0632bb9 and Flow alpha.14 started with the same released save. On the [resident route](resident44.json) every shore step was local. On the [expedition](away44.json) 682 steps ran remotely. That count stopped on return and stayed at 682 after a save, restart and another walk. The spring supplied 885 units per step and the ledger balanced on both runs. These are short travel checks. The player returned at different ticks, so total feed and stored water cannot be compared directly.

The [alpha.14 ridge flight](ridge44.json) failed the second distant view. At [Z 259](edge44.png) the pool and crest were present and Flow submitted 661 quads. At [Z 340](high44.png) the cliff was visible. The client reported a pool at Y 64, no crest height and zero quads for all 12 observations from step 371 through 791. The terrain counters in this older report are null because the harness looked in `state`. Later runs read `status`. A packet counter alone cannot establish that water appeared on screen.

The same canopy fixture on [alpha.11](shade41.json) and [alpha.14](shade44.json) went from zero drifters on bare ground to 26 under leaves. Both reached five rings, showed three drifters at reduced density and cleared them with the effect disabled or Potato selected. Each retained all 3,551,232 units.

## Findings before the next build

The alpha.19 SDK run passed 239 tests and failed two, with one ignored. The settings round trip exercised only 28 of 29 controls because it left the new opt-in camera drops at their default. A single splash also excited too much glowing water late in a closed-basin test. The next candidate reverses every effect for the setting round trip and weights acceleration by speed in the glow model. The original late-life limits stay in place. No alpha.19 binary was published.

## The spring under a full shelf

The [resident three-day trial](resident58.json) on alpha.14 delivered 885 units on every step through the 60 sprint intervals and the return at step 72,942. There were 541 airborne parcels and 473 wet shelf cells, using 1,014 of 1,024 slots. Removing the shelf dropped the measured supply from the expected 146,910 units over the next 166 steps to 146,025. The water ledger still balanced. The test stopped at the failed supply assertion before restart.

The solver can skip a whole emission when fewer than five slots remain. This trace bounds the interruption to the removal interval, without identifying the specific tick. Alpha.26 tests the limiting case with all 1,024 slots occupied and no two detached drops sharing a cell. If a new discharge would otherwise be skipped, the solver may merge consecutive parcels of a single curtain lane inside one voxel. The merge preserves volume, fresh fraction and momentum. It cannot borrow from the pool or merge across blocks. The three-day comparison and restart remain required.

The [remote three-day trial](away58.json) delivered the expected supply across 72,493 observed remote steps. Writes stayed at 7,436 and payload traffic at 1,097,742 bytes for that interval. After returning, the shelf occupied 487 slots with 528 parcels in flight. The 165-step release interval then fell short by 6,195 units, the equivalent of seven emissions. Both alpha.14 runs failed the release check before restart. The weather differed between runs. Compare the feed against the step count, not the raw storage at different times.

### Three days with the coalescing fix

[Alpha.26 with the pool loaded](loaded26.json) passed all 60 intervals of 1,200 requested sprint ticks. At the busiest observation, airborne parcels and wet shelves used 1,017 of 1,024 slots. The spring delivered exactly 147,795 units during the 167 steps after removing the temporary stone shelf. The impact fell from 63.26 blocks above the sea datum to 0.18 below it.

The game saved at step 73,116. It resumed, continued and stopped at 73,283 with 64,855,455 units supplied. The independent reader accounted for all 13,974,254 remaining units. This test exercises the loaded site and the return from disk. The distant run separately checks that the unloaded site produces no block writes or packets.

[The trip 1,500 blocks away](distant26.json) passed as well. The unloaded interval lasted 72,500 water steps, including 60 sprints of 1,200 ticks. The cumulative block count held at 7,924 and the packet tally at 1,176,275 bytes throughout. After return the shelf still intercepted the jet at 63.26 blocks. Removing it delivered all 146,910 units due over the next 166 steps. The restarted world reached 73,292 ticks, 64,863,420 units supplied and 14,127,580 remaining, with a balanced ledger.

| After the shelf came down | Looking up from the same spot |
| --- | --- |
| Pool stayed loaded | [Return to the pool](release-near26.png) |
| Player travelled away | [Return from the distant site](release-away26.png) |

Both views show bright cyan rims along the canopy. The final records contain 381 and 396 elevated wet cells. Those images are a rendering regression case. No direct camera comparison of color is valid across different weather histories.

## Swells outside the inlet

The alpha.27 candidate carries the same incident tide, wind surge, amplitude, wave limit and gravity used at the open face in an optional 24-byte header. It leaves the on-disk format alone. Surface packets stay below 18,000 bytes. A full packet can omit the extension. Closed water, distant observations and earlier versions keep their original surfaces.

Each occupied strip starts at the last simulated row, follows at most 32 blocks of loaded water and stops before the first shoal, missing column or obstruction. The [survey and surface](../../../flow/src/shore/offshore.rs) require full source blocks and at least three blocks of water. The mesh joins the exact moving rim and tapers to the surrounding section height. It samples the incident field every one, two or four blocks depending on quality. The same triangles provide the waterline for the camera. The exterior field supplies no water and does not model feedback from distant islands or carry a boat beyond the solver.

The [GPU Gems water chapter](https://developer.nvidia.com/gpugems/gpugems/part-i-natural-effects/chapter-1-effective-water-simulation-physical-models) describes continuous wave surfaces at different scales. [Tessendorf’s ocean notes](https://people.computing.clemson.edu/~jtessen/reports/papers_files/coursenotes2004.pdf) give the deep-water dispersion relation. For each existing component, preserve its frequency and phase along the coast. Resolve the incident component from the remaining squared wavenumber. A negative remainder decays offshore. The shallow-water solver still owns the breaking zone.

Run [the camera tour](../../../tools/flow_coast_views.py) with `--offshore` to compare ordinary and strong waves, switch optics off, interrupt the incoming field with a temporary barrier, reopen the channel, close the tide and enter the water. Use the released Cove archive as input.

[Alpha.27 in stock Horizon](offshore27.json) passed the obstruction and supply checks across 291 steps. The [swell](offshore-swell27.png) drew 336 exterior quads. A [temporary wall](offshore-wall27.png) took the count to zero, [removing it](offshore-reopened27.png) restored all 336 and disabling the tide took it back to zero. The final [waterline view](offshore-waterline27.png) had 217. The surface still fails visual review. Two rectangular dark strips in the swell mark the extent of the new water. A bright band is also visible overhead from below. Check both color and geometry under matching lighting before extending the range.

[Nine focused SDK checks](first61.txt) passed against [alpha.27](https://github.com/TheApple05/Flow/commit/c12e52f3209de6ae90639f8332e4fc9569fb81ee) in a debug build. This includes the isolated saturated spring, glow decay, settings round trip, negative tile addresses, depth guard, the bounded sea packet and shared vertices at each quality. These checks exclude live terrain and frame timing.

## Air in crossing currents

Alpha.29 adds [surface entrainment and wind drift](../../../flow/src/foam.rs). The server compares neighboring wet cells. Closing speeds and transverse shear can build air coverage. A uniform current, a diverging pair or layers without a wet connection cannot produce this term. Wind moves exposed surface foam separately from the water flux, in two ordered sweeps. A roof, solid step, dry edge or frozen cap interrupts the drift. The wind coefficient and agitation threshold are tuning parameters in block units.

[Bubble tracers](../../../flow/src/shore/bubbles.rs) on the client continue to drift after a burst. The ring fades after 0.37 seconds. Remaining gas contributes to the visible foam field for up to 1.25 seconds. Substeps and a diagonal contact check prevent crossing disconnected cells. This deposit is cosmetic and does not feed a second impulse into the liquid. Compare still and opposing currents, inspect the trail of a stopped fall and verify frame costs before relying on these changes.

[Ihmsen and colleagues](https://cg.informatik.uni-freiburg.de/publications/2012_CGI_sprayFoamBubbles.pdf#page=4) separate air entrainment from breaking at wave crests. The [SideFX whitewater solver notes](https://www.sidefx.com/docs/houdini/nodes/dop/whitewatersolver-.html) describe advection and finite foam lifetime. Flow uses its own bounded grid approximation and existing bubble budget.

## A saturated fall and an untouched cave

On [alpha.26](https://github.com/TheApple05/Flow/commit/a57eccc4f7c9f3b65f22f41203a9cc9193071fef), [251 SDK checks passed](../unit-a57eccc.txt). The separate mesh profiler was skipped. This includes recovering the full 1,024-slot case, momentum, heat, salinity, fresh water, interruption at a bridge, the late glow limit and the settings round trip. It does not establish that the original three-day failure is gone.

For independent coverage in generated terrain, [the cave check](../../../tools/flow_cave.py) starts stock Horizon on a new seed 42 Overworld. Its sample spans (35, −11, 22) through (53, 24, 45). Two underground runs at (49, 26) and (39, 41) should fall uninterrupted from Y 18 to −7 inclusive. A smaller window deliberately cuts across a falling column. Balanced conversion must refuse it and a protected exception must survive automatic mode and restart. Require exactly the same water block positions and states as the closed stock control and keep that control intact. The check uses no terrain edits or imported world. It measures route preservation, not discharge through a converted aquifer.

Alpha.30 adds an [ordinary waterfall pass](../../../flow/src/terrain/falls.rs) for both gameplay and Visuals. Exposed sides can sit many blocks below the terrain heightmap. A section supplies candidate cells. On the client a new sample checks the water, its falling flag, the adjacent air and coverage by a managed shoreline. Only then can the [shader](../../../flow/assets/flow/shaders/pipeline/surface.wgsl) follow time of flight from the highest contiguous visible cell. The motion illustrates the existing column. It does not spend spring water or inject gravity into a protected world.

Try `tools/flow_cave.py --optics` with the matched stock client and an installed candidate. Check the same generated ground in Smooth, Realistic, Voxel and with the effect disabled. Compare the two Smooth frames eight ticks apart, watch the corners and confirm that level states still match the control. The regular translucent terrain remains when detail is unavailable. Limits are 128 candidate cells per section, 2,048 sections and at most 256 confirmed cells per refresh within the local detail radius. The managed waterfall has its own trajectory and draw budget.

## The return flight on alpha.26

The [unmodified 0632bb9 client](install-a57eccc.json) and [flight log](ridge60.json) identify the source and settings. Both [Z 259](edge60.png) and [Z 340](high60.png) show a continuous bright fall on the cliff. In the [previous attempt](high44.png) there was a bare cliff at Z 340. In this run the high view submitted 640 quads at step 411, measured a crest at Y 191, and reported a terrain tile. The renderer did not need the depth fallback in that sample. The improved view does not test every possible tile arrival order.

The server sent 13 distant updates totaling 55,959 bytes in 131 steps. The client returned to the local stream. The world saved at step 654 and resumed with a balanced supply at 773 and 829. The wide view also shows two defects. The planted slopes end abruptly where the authored terrain meets the surrounding world. The nearby sea changes color along a straight edge as coarse water gives way to rendered chunks. Terrain blending and the distant water material need separate checks.

### Shaping the headlands

The [stock terrain survey](relief.json) records 278,528 ground heights from 1,088 chunks of seed 743712 in Horizon `0632bb9`. The [expanded map](https://github.com/TheApple05/Flow/commit/4326a09d1d4888bdd76c819d87a09caf8c644b85) uses the surrounding terrain to extend the two headlands and blend them into the world. The central mountain, lake and inlet are still authored. The [comparison](headlands.json) verified the same decompressed data in 288 protected chunks, a 198-block mountain above sea level, a 112-block main fall and no obstructions in 832 camera samples.

| Perimeter | Original 440 chunks | Expanded 960 chunks |
| --- | ---: | ---: |
| Checked boundary faces | 1,344 | 1,984 |
| Boundary heights differing from the stock survey at that column | 1,342 | 0 |
| Average absolute height difference to the next outside column | 56.81 | 0.73 |
| Height differences over four blocks | 1,295 | 60 |
| Largest neighboring difference | 185 | 32 |

The remaining height differences are present in the surveyed terrain. The perimeter moved outward, so these columns differ between versions. The [repeat flight](ridge71.json) used the same stock client, alpha.26, seven-chunk view and 48-chunk distant terrain setting. It drew 657 quads in the first high sample. The simulation saved at step 568 and continued through 678 and 734 with a balanced water ledger.

| From the sea | Original | Extended |
| --- | --- | --- |
| Z 259 | ![Original inlet](edge60.png) | ![Extended headlands](edge71.png) |
| Z 340 | ![Original cliff edge](high60.png) | ![Extended ridge view](high71.png) |

The steep square end to the forest has receded. There are still straight changes in water color, both in the foreground and along the sides. Isolate authored biome colors and Horizon's distant water from local rendering in the next comparison.

Reproduce from the repository root using the [survey grid](relief.i16.gz) beside its JSON record. These inputs contain ground heights only. The player download remains separate. The reference is [the original Cove zip](https://github.com/TheApple05/Flow/releases/download/v0.2.0-alpha.1/CascadeCove.zip), saved as `reference.zip`.

```sh
python tools/flow_showcase.py --package headlands.zip --relief flow-proof/cove/river/relief.i16.gz
python tools/flow_headlands.py --reference reference.zip --candidate headlands.zip --relief flow-proof/cove/river/relief.i16.gz --output comparison.json
```

### A climate map for the bay

The camera at Z 340 looks along rectangular strips of warm and deep ocean in both earlier maps. The next comparison keeps the extended headlands. It changes the biome stored at each column. Read the [indexed climate grid](climate.u8.gz) with its [palette and survey digest](climate.json). The grid samples Y 63 in the stock survey. Horizon stores [4,096 block biomes per section](https://github.com/horizon-rust/horizon/blob/0632bb989214233e82dcd837950a521c15d97d02/crates/horizon-core/src/paletted.rs). This map repeats a column's climate vertically, including below the sea.

The [generator](../../../tools/flow_cove.py) uses the coastal shelf, warm lagoon, deep channel and spruce valley to place the interior boundaries. It retains the natural climate at the outer join. Biomes can affect weather and gameplay as well as color. Run the two commands below after creating `headlands.zip`. Compare against the same camera and mod version. Inspect the color transition on both sides of the bay and the boundary between full chunks and distant water. The latter can remain even if the map edges improve.

```sh
python tools/flow_showcase.py --package climate.zip --relief flow-proof/cove/river/relief.i16.gz --climate flow-proof/cove/river/climate.u8.gz
python tools/flow_headlands.py --reference headlands.zip --candidate climate.zip --relief flow-proof/cove/river/relief.i16.gz --climate flow-proof/cove/river/climate.u8.gz --output climate-check.json
```

The [archive comparison](biomes.json) covers 88,792 sea-level water and seagrass columns. The longest straight line between different biomes fell from 144 blocks to 11. Six runs over 32 blocks became zero. The total number of boundary edges rose from 595 to 1,981. Look for mottling in the new map as well as long seams. These are differences in the save, before any interpolation in the renderer.

Every chunk matched byte for byte after removing the biome tags and serializing the remainder. All 7,872 columns along the join match the stock climate survey. The 112-block drop, clear camera route over 832 ticks and warm lagoon survived. The checker originally shadowed the block name reader with a command-line option. The corrected command above ran against the same generated zip.

### What changed at long distance

The [revised ridge route](ridge90.json) used [the same alpha.26 client](ridge71.json) and render distances of 7 and 48 chunks for full and distant terrain respectively. At Z 340.5 the uninterrupted warm band on the west recedes. A darker staircase crosses the middle of the inlet. **The save passed its geography checks but the distant color still needs work.** The number of straight boundaries in the archive does not predict how the distant tiles will look.

| [Original extended map](high71.png) | [Column climates](high90.png) |
| --- | --- |
| ![Earlier color bands](high71.png) | ![Blue steps in the middle of the bay](high90.png) |

The [approach](approach90.png) now shows the cliff. A previous capture facing sky had a positive water draw count. The [camera check](../../../tools/flow_cove_run.py) waits for the destination before aiming and checks the angle again before accepting the frame. The [nearer ridge](edge90.png) and [return to the pool](return90.png) show water at both distances. Twelve distant updates carried 51,660 bytes in the final hold. The spring survived the return and reload with zero reported balance error.

## Banks, atmosphere and the waterline

All these gameplay samples use [alpha.26](install-a57eccc.json). [254 SDK checks passed](../unit-c12e52f.txt) for the separate alpha.27 source. The standalone mesh benchmark was skipped.

| Trial | Observation |
| --- | --- |
| [Split bed](banks60.json) | Each style and the stock view kept all 81 sources, or 648 eighths. [Looking down](split-bed60.png) distinguishes the black concrete from the sandstone. At [eye level](mirror60.png), the reflected bank breaks into horizontal strips. The block count and submission tests passed despite this defect. |
| [Change the floor](bed60.json) | Changing the floor from sandstone to slate changed mean brightness by 100.62 near the camera and 98.53 in the farther sample. After returning to sandstone the near reading was 172.57 compared to 172.44 before the swap. |
| [Two neighbors](neighbours60.json) and [reload](neighbours60-reopen.json) | The shore kept 401,408 units while a separate automatic channel moved water. Reopening and testing overlap protection passed. |
| [Light and air](twilight60.json) | The dawn view submitted eight fog patches. The noon view had none. Sixteen patches glowed after a coastal disturbance, four remained at rest and the switch removed all glow. The thermal view submitted seven steam patches. These counts measure submitted geometry. |
| [Rain first](wet-control60.json) | Seven exposed cauldrons and zero sheltered cauldrons filled. The sponge control then received 89 units of residual rain on top of 995,328. It failed before placement. Allow the weather strength to reach zero and keep the strict starting volume. |
| [Camera crossing](split60.json) | Eleven checks passed, including rise, evaporation, teleport, settings and volume. The [middle frame](split60.png) showed full immersion with all 16 patches submitted. Repeat with the eye at the specified height and pitch using the view camera. Retain actual movement for the rise. |

### A thin reflected wall

A reflected ray previously sampled at nine increasingly separated distances. It could jump from open water over a single-block bank. Alpha.31 tries [Amanatides and Woo's grid traversal](https://www.eecs.yorku.ca/~amana/research/grid.pdf#page=2) in two dimensions. [The inland shader](../../../flow/assets/flow/shaders/pipeline/inland.wgsl) checks the ray's height interval in each visited column and advances both axes on a corner hit. It stops at the survey boundary, 23 blocks or 28 visited columns. This remains an approximation using the block color, light and canopy samples available to the mod.

Run [the pool test](../../../tools/flow_banks.py) with `--mirror`. Use an unchanged camera and floor, switch the far wall from red to blue and back to red, then compare only the central 16% of the width and from 47.5% to 75% down the frame. A responsive pixel's red-minus-blue difference must exceed the same-color repeat drift by more than two levels in both comparisons. Report the number of completely unresponsive rows. Review the full image as well as the numbers.

Both clients ran stock Horizon `0632bb9` at 960 × 540. The two sets below are independent installs, each with the same black concrete and sandstone floor. Each sample area contains 22,797 water pixels in 149 rows. Read across from left to right to check reversibility.

| Build | Red concrete | Blue concrete | Red again | Responsive | Rows missed |
| --- | --- | --- | --- | --- | --- |
| [Alpha.26](wall26-build.json) · [Readings](wall26.json) | ![Red control](wall26-red.png) | ![Blue control](wall26-blue.png) | ![Control repeat](wall26-red-again.png) | 6,861 (30.10%) | 87 |
| [Alpha.31](wall31-build.json) · [Readings](wall31.json) | ![Red bank](wall31-red.png) | ![Blue bank](wall31-blue.png) | ![Bank repeat](wall31-red-again.png) | 19,871 (87.16%) | 1 |

The mean color response rose from 5.41 to 12.20 red-minus-blue levels. The mean difference between the two red views was 0.051 and 0.053 levels respectively. The one missed row in the later build was Y 401, counting from zero at the top. In a second view with a short white section between taller orange and wood sections, the [three broken bands](wall26-realistic.png) gave way to [three vertical shapes](wall31-realistic.png). The sections share an approximate tint. This test does not measure exact silhouettes, reflections of moving entities or the shader's frame cost.

### A moving berth

The [alpha.26 dedicated session](hull-position26.json) advanced by exactly 6, 12, 18 and 24 steps during slow delivery. On restart the rapid delivery hit 1, 2, 3 and 4. The water did not advance in either frozen interval. Each wave added 212,992 units. The chest boat carried 3,072 units across the restart, emptied them back into the pool and surfaced unoccupied from Y60 to Y62.68.

**Capsize still failed.** The centers of the two berths differed by nearly three blocks along Z. The second pulse was still aimed at Z11 while the boat was at Z13.51. The passenger left but the hull remained upright. The [next test](../../../tools/flow_boats.py) aims once at the measured stations, keeps a fixed source during each wave and records the exact brush footprint. Inversion, observer agreement, righting and reboarding remain required.

### A ripple travelling over a shelf

Alpha.32 changes the local disturbance field on ordinary Horizon water. The previous solver used a single speed of 0.34 block per tick, regardless of depth. The [new calculation](../../../flow/src/surface.rs) uses the [linear shallow-water speed](https://www.clawpack.org/riemann_book/html/Shallow_water.html) for a measured bed and a [harmonic mean at each shared face](https://hplgit.github.io/fdm-book/doc/pub/wave/html/._wave-solarized003.html). The model assumes one block per metre, 20 ticks per second and an effective depth between 0.25 and 8 blocks. These limits bound the simulation. Missing beds keep the original speed.

A shallow, muddy bottom damps the wave. The measured current carries the disturbance and its velocity, along with the foam. Dry neighbours and separate surface levels stop the exchange. The contact ring follows the source flow and retains its path check against intervening walls. Wind and long swells keep their own timing when the disturbance field rests.

Test the same impact in shallow water, a deep channel and marsh water. Reverse a grade, repeat the impact, then watch it settle. These local effects never move the server's water or replace its volume ledger.

## Returning to Smooth

[Alpha.26](https://github.com/TheApple05/Flow/commit/a57eccc4f7c9f3b65f22f41203a9cc9193071fef) on unmodified Horizon `0632bb9` · [20 frames and water readings](views26.json) · [Sound measurements](levels26.json)

The [camera route](../../../tools/flow_coast_views.py) crossed the fall, underwater window, crest, estuary, waterline and cliffs in High at 1024 × 576. Across 15 live views the spring supplied 946 steps without an unexpected volume edit. The next five views held server step 1,181 and the same client observation, 1,180. Changing styles left the server readings unchanged. Releasing the clock added 29 steps of supply.

| Smooth | Realistic | Voxel | Geometry | Return to Smooth |
| ---: | ---: | ---: | ---: | ---: |
| 2,041 | 2,041 | 2,042 | 1,610 | 1,904 |

These are submitted water quads. **137 fewer quads** returned in the last column even though the water packet was unchanged. The diagnostic cleared accumulated bubbles by setting their budget to zero. A return to Smooth seeded only the newest bubbles. Keep the history while the diagnostic is open, draw none of it during inspection and compare positions, age, burst state and the full submitted surface on return. A new origin, stale packet or explicit bubble budget of zero must still retire the old cloud. Compare the same change in game over the curtain, channel, crest, estuary and underwater window.

### Sound behind a wall and under leaves

The [stereo test](../../../tools/flow_sound.py) used 48 kHz and master gain 0.00001 in a disposable profile. The disabled and muted rain controls were silent. Moving between the two sides of the fall reversed the pan. The wall reduced RMS by 6.54 dB compared with the reopened path. Diving reduced it by 9.72 dB. The sample difference ratio on leaves was 0.222, above the oak controls of 0.087 and 0.091. This measures a change in frequency content. Judging how natural the rain sounds in play still requires listening.

## A generated cave with two drops

In the [alpha.26 preservation run](cave26.json), the stock generator at seed 42 produced two 26-block falling columns at X/Z (49, 26) and (39, 41). The [test](../../../tools/flow_cave.py) copied the generated world for Flow. The preview flagged a build, an open edge and an uncertain supply. Ordinary adoption was blocked. After declining conversion, preserving the region, enabling automatic mode and rejoining, all 1,582 water states still matched the stock sample. That includes 454 falling blocks. Each check compared the state at each coordinate. The original stock sample was rechecked at the end.

## Following the irregular ocean boundary

The [exterior mesh](../../../flow/src/shore/offshore.rs) now measures distance to the nearest end or side of every surveyed strip. The calculation follows a shoal between open channels. It reuses the field while coverage is unchanged. Both surface shaders receive four corner weights, the actual sample spacing, two rim foam readings and a surveyed depth in the original four color bytes. The lighting approaches the section material near the edges. This adds no server state or network bytes.

Reproduce the [alpha.27 seam](offshore-swell27.png) on the same inlet. Compare the roll and crest of the wave inside, the side of the island, both far edges and the underwater band. Check the wall, restored channel and closed tide again. The candidate needs an in-game comparison.

## Crossing a sloping wave

On the [alpha.27 waterline](offshore-waterline27.png) the bright strip begins at pixel row 284. Between that row and the one above, at least one channel jumps by 32 or more out of 255 in 721 of the middle 768 columns. The longest uninterrupted run spans 690 pixels. The same scan over the [view from above](offshore-swell27.png) finds at most 91 columns and a longest run of 20. These are diagnostic counts from different cameras.

A tilted face has vertices above and below the camera. A test against the vertical component of the viewing direction alone can light its upper half as submerged and its lower half as open air. The geometric normal and the direction to the camera give the side of the triangle. Apply the optical perturbation after that decision. The cheap, inland and full lighting paths need the same behavior.

Use [the same coastal route](../../../tools/flow_coast_views.py) with `--offshore --transect` for both builds. Hold the incident wave and point the camera level at 62.12, 62.89, 63.12 and 64.35 blocks. Record Smooth, Realistic and geometry at each height and verify the water remains held before resuming. Read the full image as well as the central 19 row differences. A real crest or a distant shore can also make a horizontal line.

## Two players and a held wave on alpha.29

The [stock installation](install29.json) comes from [000ab92](https://github.com/TheApple05/Flow/tree/000ab921e13edc5cfe73dd8ea575d1428300f1ff/flow). The client and dedicated server used the native mod with the same installed digest on [nightly 0632bb9](https://github.com/horizon-rust/horizon/commit/0632bb989214233e82dcd837950a521c15d97d02). The [portable package](portable29.json) passed a separate archive and module check. The two-player results below cover native gameplay only.

* [Dedicated server](paired29.json) · The dam and laboratory gates ran with a host and guest. The dam kept 4,488 units across all four readings. The lab held 800 through 100 distant steps, re-entry and server restart. The restored shore had 13,825,963 units and zero balance error. The spectator changed local style to Voxel while the operator controlled the supply.
* [Integrated LAN](lan29.json) · The guest joined, visited both gates and rejoined. The last closed dam reading was 662 on each client. These tests allow in-flight snapshots to arrive a step apart.
* [Offshore survey](sea29.json) · Closing the inlet with a wall took the surface beyond the inlet from 336 quads to zero. Reopening brought back 336. Turning off the ocean boundary removed them again. At the [waterline](level29.png), 217 were visible. See the [swell](swell29.png) for the remaining rectangular edges beside rocks.
* [Style comparison](views29.json) · Fifteen moving views and five held views ran at a 24 FPS capture cap. In packet 1189 the silhouette and the dominant white curtain are hard to distinguish between styles. The first and last Smooth submissions differ by 90 quads. The packet alone does not freeze all client effects. Repeat with the later bubble retention and material changes.

| [Smooth](smooth29.png) | [Realistic](realistic29.png) | [Voxel](voxel29.png) |
| --- | --- | --- |
| ![Smooth from the pool](smooth29.png) | ![Realistic from the pool](realistic29.png) | ![Voxel from the pool](voxel29.png) |

The [dedicated harness](https://github.com/TheApple05/Flow/blob/0eecdb15db2a223bae7ee258664d69864a215b61/tools/flow_loopback.py) also exposed a setup error in a separate swimming test. Both players held forward while standing on the floor. The server recorded 13 steps and zero strokes. [The revised test](../../../tools/flow_waders.py) keeps the submerged walk and adds an explicit kick before checking strokes. The gate results above do not establish that the kick works.

## A drifting boat and a stock host

The [Flow Visuals guest](visuals29.json) joined an unmodified host. The guest used Smooth, Realistic, Voxel, Off and [Smooth again](client29.png). The stock reservoir started at 800 eighths behind a barrier. Once open, the test recorded 128 occupied water cells, including 25 downstream. This case covers local visuals on a stock simulation.

The [chest boat replay](capsize29.json) used the full mod on a dedicated server. The draft rose from 176 to 215 mm under cargo, then to 258 mm with a passenger. After four 13-block charges spaced six steps apart the hold carried 3,072 units. A separate reader found those units in the save. After restart, bailing returned them to the pool. The unoccupied [chest boat rose](afloat29.png) from Y 60 to 62.68 in 142 ticks.

The fast case **failed**. It supplied another 212,992 units across four consecutive steps. The boat moved from X 0.464 to 1.639. At yaw zero the targeted rail moved from column −1 to column 1, outside the test disk centred at X −2 with radius two. The boat sank to Y 60 with the passenger aboard. The largest sampled heel was 874 per thousand of the threshold. The later empty boat was upright. This leaves inversion, passenger ejection by Flow, boarding prevention and righting unproven.

The [next trial](../../../tools/flow_boats.py) remeasures the occupied rail for every charge, records the sampled position, load and heel, and keeps the same number of water units, pulse timing and capsize rule. A diagnostic brush that can follow a hull tests stability under a controlled load. It does not show how likely a natural wave is to overturn a boat.

## Rain collectors and a dive on alpha.26

The [updated harness](https://github.com/TheApple05/Flow/tree/f5efbce3d21e4318b70e4380780fa70c9e8897fb/tools) used the same stock installation as the [first camera and weather controls](#banks-atmosphere-and-the-waterline). Both retries passed.

**Containers.** In the [first survey](collectors26.json) of 1,024 stock cauldrons, rain filled five exposed collectors and none of the 512 under stone. [After reload](sponge26.json) six exposed collectors held water and the sheltered ones were still empty. For the separate sponge check the harness waited for clear weather before measuring the full pool. The sponge absorbed exactly 64 blocks, taking the pool from 995,328 to 733,184 units. It remained wet across reload. Removing it left the same total. The sponge counts as a block edit. These measurements do not demonstrate a finite reservoir inside a vanilla cauldron.

**Camera.** [Twelve checks](lens26.json) passed on a level 17 by 17 pool. All 6,936 eighths remained. The droplet option started off. With it enabled the player surfaced once, shedding 16 visible droplets. The dry and teleport readings had none. Potato rendered three on a later exit. A flat pool does not cover sloping crests or camera motion through foam.

| [At the surface](split26.png) | [Coming up](rise26.png) | [After drying](dry26.png) |
| --- | --- | --- |
| ![Part of the frame below water](split26.png) | ![Sixteen drops after surfacing](rise26.png) | ![Dry view of the pool](dry26.png) |

## Wind behind a bank

[Alpha.42](https://github.com/TheApple05/Flow/commit/623b9c66dc7262ca3d6366564cd29107125fa295) computes incoming wind across the local shore. Reduced wind stress can persist far beyond a bank or forest. [Markfort and colleagues](https://agupubs.onlinelibrary.wiley.com/doi/full/10.1029/2009WR007759) measured recovery distances on the order of 40 to 60 canopy heights. [The Canadian Small Lake Model study](https://gmd.copernicus.org/articles/12/3045/2019/gmd-12-3045-2019.html) illustrates how surface roughness changes that recovery. Flow uses a simplified 40-block reach per block of relief, clipped to the observed site. The attenuation curve, short overhangs and storm front are game approximations.

The [local sweep](../../../flow/src/lee.rs) starts at the upwind side and interpolates between cells for diagonal winds. A low overhang shelters its own water and reduces wind downwind. The full local grid drives current, foam and spray. For the high-detail shader, each 4 by 4 tile transmits mean exposure over its wet cells. Together with the incident vector and identifier this costs 86 bytes on windy updates with room. Older frames and crowded messages can omit the effect. Save data and the authority for water volumes remain unchanged.

[The two-pool test](../../../tools/flow_wind.py) starts with level water. A two-block bank borders one basin. Measure both currents with a 12-block-per-second wind for 15 water steps, then reverse it for 26 steps. The initial state must be still. The sheltered water must move more slowly under the first wind, and both currents must reverse. The exposed and sheltered pools must retain their combined volume. The client test is pending.

## Water on the leaves after three days

| [Alpha.26](under-leaves26.json) | [Alpha.33](under-leaves33.json) |
| --- | --- |
| ![Blue squares under the branches](under-leaves26.png) | ![Wet foliage seen from below](under-leaves33.png) |

The [return test](../../../tools/flow_canopy.py) starts each client with a fresh copy of the public Cove and the same day-three water save. It looks up at noon from (2.8, 65.1, 10.9) using High detail at 1,024 × 576. The [shading change](https://github.com/TheApple05/Flow/commit/eb02cf1a96575a9b24662576aa829fda682f6f30) keeps shallow films on elevated blocks separate from deep immersion.

The two flanks contained 4,723 strongly cyan pixels before the change and zero afterwards. Switching off optics and returning to Smooth gave 4,714 and zero. The bright center of the falls stayed visible at 8,242 and 8,765 pixels on the first pass. The two launches froze at steps 73,393 and 73,412. This compares repeated views with 381 shelves each. It does not establish pixel equality between simulation steps. Pale angular edges under the leaves are still visible in the second picture and with geometry alone.

## Bottom steps, strokes and leaving water

[Dedicated run on alpha.29](kick29.json) with the [kick test](https://github.com/TheApple05/Flow/blob/e9fc2a9f9345b554ab1933f8458e1150c0813045/tools/flow_waders.py). Two players walked on the bed, then held jump and moved forward. The first section ended with 12 strides and zero strokes. After the kick the observer read 14 strides and five strokes. The two lanes held 2,379,776 units throughout. Disabling drag left the armored player's ballast at 63. Disabling equipment gave both players drag 36 and ballast zero.

**The exit check failed.** The test teleported both players several blocks onto the bank. Coating fell from 20 to 11 to zero without a drip. [Trail tracking](../../../flow/src/waders.rs) returns the remaining film at the last contact when consecutive positions differ by more than 1.6 blocks horizontally or 2.5 vertically. The original criterion confused that safeguard with a continuous walk. The [revised two-player trial](../../../tools/flow_waders.py) checks the teleport separately, then walks one player through the shallow lane and up onto dry stone. The observer must see drips and a footprint while the balance remains exact.

### Following the rail as the boat moves

The [tracking trial](heel29.json) on alpha.29 used the [same four charges](https://github.com/TheApple05/Flow/blob/cc6ac706a156ac9217e80f1edb2003aa16d55d02/tools/flow_boats.py), 212,992 units in total. The last rapid charge crossed 1,035 per thousand of the capsize threshold. The server registered a rider when the hull first inverted and none by step 20. Both clients reported 180° roll and boarding closed. A mount command left the rider count at zero.

**Righting failed.** The boat sat at (1.738, 60, 12.398) while the observer camera still faced (0.5, 63.2, 11). The empty-hand attempt left the boat inverted. A reported angle alone does not establish that either person could see or reach it. [Follow the hull underwater](../../../tools/flow_boats.py), record the eye and hand at the click, capture the immediate result and check that a rider can board after recovery. This test forces a wave and cannot establish a natural capsize frequency.

## When a rock splits the waterfall

In the [Symplect3D garden waterfall study](https://github.com/tuzuminami/symplect3d/blob/main/prompts/recipes.md#11-garden-waterfall), splitting a stream tests whether its landings stay distinct. [Waterfall Simulation with Spray Cloud in Different Environments](https://www.jstage.jst.go.jp/article/artsci/15/3/15_111/_article) examines how the area in front of the fall affects its spray. For the Cove, look for mist where the upper shelf intercepts the flow, then look for the rest of the fall reaching the lower pool.

Starting with alpha.49 the server records the strongest collision in each of the five lanes every step, including strikes against a solid. Force varies with the mass and vertical speed of the arriving water. These observations carry no volume and do not survive a reload. An optional header adds five bytes and seven per landing, up to 40 bytes per near update. With insufficient packet space or a distant view the original single cloud remains available.

The [renderer](../../../flow/src/shore/mist.rs) groups adjacent contacts at similar heights, assigns the existing eight layers between them and samples sunlight and wind. Potato and Low share three layers across the strongest zones. The mist is a visual approximation. It does not solve three-dimensional airflow around each obstacle.

Run [the shelf check](../../../tools/flow_coast_views.py) with `--split` on the public Cove. It requires at least two plumes separated vertically by more than 45 blocks. Hide the mist while keeping the impacts active, remove the shelf and check the resulting fall, spring rate and balance. Gameplay verification of this change is pending.

## Bubbles after a style switch

**The disappearance reproduced at every camera on alpha.34. The [change to bubble history](https://github.com/TheApple05/Flow/commit/5a43ed6aa191f5b4fa2cc812ab15fdfdbd75783e) brought the draw count back exactly at all five on alpha.36.** On each view [this test](../../../tools/flow_coast_views.py) with `--study` holds the current water packet, tries Smooth, Realistic, Voxel and geometry, then returns to Smooth and resumes the spring. Each run used the public world and the same Windows client revision at High detail. The water step can differ between launches. Compare the beginning and end of each row within a build.

| View | [Alpha.34](matched34.json) first → last | Loss | [Alpha.36](matched36.json) first → last | Loss |
| --- | ---: | ---: | ---: | ---: |
| Curtain | 2,243 → 2,162 | 81 | 2,312 → 2,312 | 0 |
| Channel | 2,341 → 2,200 | 141 | 2,426 → 2,426 | 0 |
| Crest | 2,418 → 2,284 | 134 | 2,341 → 2,341 | 0 |
| Estuary | 2,163 → 2,152 | 11 | 2,150 → 2,150 | 0 |
| Window | 2,179 → 2,102 | 77 | 2,137 → 2,137 | 0 |

| [Smooth](before36.png) | [Geometry](geometry36.png) | [Return to Smooth](return36.png) |
| --- | --- | --- |
| ![Current after the fall](before36.png) | ![Shape of the water](geometry36.png) | ![Restored channel](return36.png) |

The native test also compares bubble positions, ages, burst state, vertices, UV coordinates and colors before and after a held diagnostic. The shader clock keeps running in play. Equal draw counts do not imply identical pixels.

In the [other moving and held views](views34.json) the [Realistic curtain](channel34.png) has narrow silver channels with long, nearly parallel streaks. Check the falling edges and spray in motion when changing this material.

### Light through the last few blocks

Alpha.50 carries each lane's landing elevation in the existing alpha byte of the built-in Realistic curtain. The client reconstructs a height within 0.38 blocks over the normal range. The reserved value 255 means that the stream has no observed contact. Smooth, Voxel, geometry inspection and external materials keep the old byte.

The [fall material](../../../flow/assets/flow/shaders/pipeline/shore.wgsl) stretches patches of clear green and silvery water on the flight clock. A faster jet begins breaking up farther above the measured landing. The edges shed irregular clusters, and white water at the bottom fades when the impact disappears. This changes neither the path of a drop nor its force. Check the moving edge at the upper rock, the longer fall beside it and the gaps between them in the five held views and during a diversion.

### Extension compatibility on alpha.29

[Flow 000ab92](https://github.com/TheApple05/Flow/tree/000ab921e13edc5cfe73dd8ea575d1428300f1ff/flow) ran beside Lockkeeper, Estuary and Tideglass on stock Windows Horizon `0632bb9`. The [session record](extensions29.json) identifies all four source hashes. The [camera below the surface](tideglass29.png) shows the independent underwater observer.

* The server denied writes at first. With writes enabled, Lockkeeper moved 256 units and registered 0.765 blocks of hull displacement.
* Estuary had proposed 1,580 units over 40 steps when access stopped. Its counters held after revocation. Tideglass went from zero submerged observations to 49.
* The sealed test started and ended with 13,453,175 units. Both balances had zero error.

### Build provenance

The [alpha.37 client and server](install37.json) used the same Flow source hash on the January 1 stock runtime. [267 SDK checks passed](unit37.txt), with the opt-in timing test excluded. The [alpha.50 source](https://github.com/TheApple05/Flow/tree/79bf201917a5a7e7a107e8754352fd646355e2f2/flow) combines the subsequent changes. Keep the older evidence tied to its own build when assessing that candidate.

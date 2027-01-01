# Cascade Cove trials

[Roadmap](../../FLOW-ROADMAP.md) · [World generator](../../tools/flow_cove.py) · [Water check](../../tools/flow_cove_run.py) · [Measurements](isolated-splash.json)

## Play and compare

[Install Cascade Cove](../../FLOW-SHOWCASE.md) · [Dam and waterfall movies, stereo levels, LAN and optional add-ons](motion/README.md) · [Gate and shore timings with raw samples](timings/README.md) · [Source and runtime](upstream.md) · [Release checks](review.md)

## Repaired packages

The [launcher installations](recovery/launcher.json) match the [repair](https://github.com/TheApple05/Flow/tree/2676f816eb5a21794f4272f43737579490c6f505/flow). The [stock game replay and dedicated pair](recovery/README.md) passed. The spring supplied 1,817,790 units in 2,054 steps. Both players and the saved file agreed on 109,731 units in a tray above the sea. The two gates, rejoin, permissions, release of elevated water and a server restart ran on the packaged native client and server.

## First native packages

**The first 0.2.0-alpha.1 packages are held for a water simulation fix.** The official 0.2.151 launcher installed the native client and exported the dedicated server from the same archive. Two local clients agreed on dam operation and on 13,998,686 total water units after the return visit. Their readings of *all* high pools five ticks apart differed by one unit (109,654 then 109,653). The test stopped there. The tray needs a separate measurement from water on other rocks.

With the experimental WebAssembly package on stock `66610a2`, a 198-block shelf raised the impact by 63.44 blocks. The gauge at (0, 126, −6) read a depth of 0.514. After removing the shelf the spring was stuck at 292,050 supplied units. The step 1,430 save held 99 ledges and 925 free droplets of 1–3 units each, all at maximum age. Replaying the save with the same cliff geometry missed all 800 requested supply steps, including a second shelf placement and removal. The inventory still balanced. A zero balance error alone cannot prove that a stream is alive.

Horizon built and checked [both 0.2.0-alpha.1 archives](packages.json) for 26.4.1 on `66610a2`. The gameplay archive contains 44 files. The optional client-only Visuals archive contains 12. All match revision [409f4ce](https://github.com/TheApple05/Flow/commit/409f4ce62b156ce3f17eb7f2707ceccd59b0f03b), including the gameplay [lockfile](../../flow/Cargo.lock) added after the [127 tests](unit-e6ca70e.txt). We checked the checksums of all 44 registry archives against that lockfile.

Both archives also passed Horizon's `fits` metadata check against `b7fad5b`. Gameplay evidence applies only to the engine named in each run. Users must choose one archive and trust its native source before building.

### WebAssembly experiment

The same project also produced a 4,918,741-byte WebAssembly archive on the pinned SDK. Horizon's `check` accepted it. Its `fits` results were “made for” on 66610a2 and “fits” on b7fad5b. The six public type layouts and the dependency lockfile match the native package. This is an installation experiment. Test loading, water movement, saving and performance independently before recommending it.

| Field | Value |
| --- | --- |
| Archive SHA-256 | `a76e0ed105ef699d6099fca15bafa18aa065fc3c930b808a77eab811f1baaaa7` |
| Rust | `1.99.1 58cf8f9c35b355199727627d07ae34a4e2846d67` |
| Compiled module | 20,658,911 bytes |

Prepare a fresh project with `python tools/flow_wasm.py PATH_TO_PROJECT`. In that folder run `cargo horizon-mod build --wasm`. From the repository run `python tools/flow_wasm.py PATH_TO_WASM_ARCHIVE --check PATH_TO_NATIVE_ARCHIVE 409f4ce` for the above candidate. This compares the module digest with its manifest, checks each source file against Git and checks the native interface. Different builds may have different hashes. The comparison rejected seven altered archives covering the lockfile, side declaration, module header and content, layouts, extra files and duplicate metadata.

## Pools above the shore

A waterfall can land on a block, collect on top, leave through a gap or split over two edges. Remove the floor and the retained water falls. The [shelf solver](../../flow/src/ledge.rs) stores a separate layer up to one block deep on as many as 512 loaded supports above the main shore. A high pool can share a horizontal location with a lower one. The lower pool keeps its composition, current and level. A body can stir the upper water and deflect a falling stream. A swept collision covers drops travelling farther than the body height in one tick.

**Sustained discharge.** The [4,500-step solver replay](recovery.txt) started from the stalled WebAssembly save above (SHA-256 `b5611a21db6a15e4eb257d8297ba38019c439652fe1f8c97c8e0af57dfbbbfbe`). It used the generated Cove's solid blocks, with the 198-block shelf present on replay steps 251–3,600. The saved state was decoded again at steps 180, 3,599 and 4,200. The source delivered exactly 885 units on all 4,200 live steps and was shut off for the last 300. The water balance stayed exact and the shared budget stayed at or below 1,024. This replay exercised the solver and save code outside the game. The [regression test](../../flow/src/ledge.rs) also constructs the saturated starting counts without needing that save.

The wet cliff and the tray can change independently. The earlier server save at step 1,891 held 109,647 units of freshwater on the 63 tray cells and five units elsewhere. The [two-player test](../../tools/flow_cove_server.py) now compares the selected inventory from both clients to the saved cells on disk and checks global conservation separately.

**Isolated test at step 233.** After inserting a shelf 62 blocks above the origin, the [independent save reader](../../tools/flow_water_check.py) found [15,910,987 units in the lower water, 77,773 on 127 high cells and 56,747 in flight](ledge.json). The sum of 16,045,507 equals the initial 15,728,640 plus 206,205 supplied and 110,662 net ocean inflow. The 167,837-byte save survived a second read and the next step matched byte for byte. Fifteen checks passed across split outlets, jet contact, camera height, volume, migration, rejected packets and sampling. The original FCS2 Cove retained all 13,990,239 units after migration.

The client uses the mesh triangles for the camera crossing and the upper layer's own sediment, air and fresh fraction. A sampling API call above the shore does not claim a column of ordinary block ticks. The SDK accepted the camera hook. **Gameplay checks pending** for the shelf, submersion timing, boat support, and a second player. High water has no stock block swimming proxy or independent dissolved color grid yet.

Water on high supports uses FCS5 and FCV6. With no high water the writer still uses FCS4 and FCV5. The snapshot used 15,311 bytes. A saturated test used 17,999 bytes. High cells and airborne parcels share 1,024 slots. When full, a transfer waits or a parcel deflects. Use the same build on both ends and keep a backup before opening a world.

## Color and water samples

The [transport changes](https://github.com/TheApple05/Flow/commit/85d5254634dcec6b5f9a5c3330c875a4c017a1b0) apply to the 32 by 40 shore solver. Temperature and normalized material indices travel in surface flux, pumps, measured buckets, splashes and retained water. Salinity uses counted fresh and total volume. Fall water enters fresh, the Cove starts saline, and newly sampled inland water starts fresh. A finite bed deposit can enter suspension and settle. Warm, lit, quiet, nutrient-rich water encourages algae. These indices model appearance and local conditions. They do not represent measured concentrations in real water.

In an isolated Rust test, a copy of the earlier sealed save at step 5,078 upgraded from FCS2 to FCS3 and retained **13,990,239 units**, including 34,601 airborne. An independent Python read agreed. Saving, reopening and advancing both copies one step produced identical data. The upgrade initializes previously absent tracers from local conditions without replacing the recorded mud or fresh volume. Back up the world before testing. Earlier readers cannot open FCS3.

The display message averages dissolved color by water volume over four-block squares. A coarser temperature field controls visibility underwater. The client receives no authority to change either. With 1,024 parcels and impact coordinates the maximum observation was **17,999 bytes**. The independent run covered 27 checks across transport, buckets, contacts, decoding and visibility. The stock native SDK accepted both project variants and Naga compiled the updated lagoon shader. These results still need a visual comparison in play. The atmospheric and ground stores do not yet preserve every dissolved tracer separately.

## Bubbles and waterfall spray

The renderer seeds bubbles from sampled whitewater and a fall that actually reaches the pool. The initial downward motion gives way to buoyancy. Currents move the bubbles, two touching bubbles can merge by volume and a burst produces a short ring. The last bubbles keep rising after the feed shuts. These are local tracers of entrained air. Their number changes with graphics settings. They never enter the server's water balance. Small splashes also use the game's bubble particle near ordinary falls.

The mist plume follows the impact, amount of water, height of the fall and sideways deflection. The upper light tier checks nearby cliffs along the sun direction. Dense illuminated mist can show part of a primary rainbow. The shader uses an angular approximation with red on the outside and blue inside, following [Practical Meteorology, chapter 22](https://www.eoas.ubc.ca/books/Practical_Meteorology/prmet/Ch22-Optics.pdf#page=7). It is not a full spectral model.

The local tests check coalescence, duplicate observations, detail budgets, cutoff and the high shelf. The focused suite passed 38 checks, and the two mod variants passed the SDK type check. Naga accepted the bubble and mist shader. Validate actual visibility above and below the water, with a shelf and without it, before marking the appearance complete.

## Native SDK checks

**[127 passed](unit-e6ca70e.txt) at [e6ca70e](https://github.com/TheApple05/Flow/commit/e6ca70e98d389c78dfd5c22e1ce6dadba9565cae)** on the unmodified native SDK 66610a2. The suite includes a fast curtain crossing, capture on a high shelf, two outlets, camera immersion and a maximum occupancy packet. The first pass at 6047e81 failed one old assertion. It expected an automatic region to take over an existing stream next to it. The revised migration check exercises continued ordinary water ticks, no automatic queue entry, and the change in behavior after explicit ownership. This correction changed only the test. The Windows GNU test executable ran on one test thread with warnings denied.

All [116 native SDK tests](unit-208510b.txt) passed at [208510b](https://github.com/TheApple05/Flow/commit/208510bff77fc0bd0f559ec824d47685626ef752). The Windows GNU compiler used the unmodified Horizon `66610a21ef0f07dd79a9c333f58d96a10c3b4186` SDK, Rust 2024 edition, warnings denied and one test thread. The run includes legacy saves, underwater color and visibility, wind, pressure pulses, the degree of shelter from a cliff, air tracers, and brushes. It tests the same 41 file project staged for packaging. The clock in the test log measures unit tests only.

The Windows SDK for stock Horizon `66610a21ef0f07dd79a9c333f58d96a10c3b4186` ran 96 tests with warnings denied and a single test thread. All passed after a regression test exposed a truncated settings record. The tests include legacy saves, region protections, gate storage, partial blocks, rain, groundwater, sub-block films and the extension protocol. In-game checks are recorded separately.

## First circuit on the packaged world

The [Windows session](integrated.json) used [Flow b551dc2](https://github.com/TheApple05/Flow/commit/b551dc26a185362ab7c0641cf0b461ac7b8bfdb5) through the official native development loader and a newly installed copy of the [1,207,413-byte showcase](world.json). The stock SDK and run-time revision was `66610a21ef0f07dd79a9c333f58d96a10c3b4186`. The integrated client ran offscreen at 1024×576 with a 24 fps cap and audio off. This run tested functionality. Clean release installation, sound output and uncapped performance require separate checks.

| Action | Observation |
| --- | --- |
| Start and stop the supply, close the ocean, disable waves and splash | 13,802,765 units before and after the splash. All external counters stayed fixed for 148 steps. Reopening the supply resumed impacts. |
| Run rain, enter the pool, then dip and pour a single bucket | Rain entered the accounts, the body displaced 116,171 ml, and the bucket removed 256 of 4,096 units. Its item data carried the measure and composition. Pouring returned all 256 units. |
| Insert a temporary 11×9×2 stone shelf in midair | The latest impact rose from −0.18 to +63.26 blocks relative to pool level. Removing the 198 new blocks brought it back to −0.18. |
| Open and close each gate twice | The Dam retained 4,488 eighths and the lab retained 800 eighths. Client block volumes agreed with server totals and the fixed structures stayed intact. |
| Change the water style, quality and guide pages | All three styles and six quality choices were selectable. The nine site commands and, separately, their nine Travel buttons reached the expected coordinates. Both camera routes visited distinct points and restored Creative at the deck. |
| Quit with external exchange closed and 371 airborne packets, reload and visit the sites | The independent save reader counted **13,990,239** units at steps 5,078 and 5,643. Airborne water fell from 34,601 to 4,595 units. Liquid water in the pool rose by exactly the difference. Soil held 824, groundwater 31 and beads 59 on both reads. |

Use a disposable showcase with an operator. Each script requires `--ctl PATH --socket ENDPOINT --out NEW_REPORT.json --disposable`. Run [the supply check](../../tools/flow_cove_run.py), then the same command with `--gates`, [the guide](../../tools/flow_visit.py) with `--guide --tours`, and [the bucket and shelf check](../../tools/flow_contacts.py). Seal the shore with `/flow dryfall`, `/flow tide false`, `/flow waves 0`, `/flow shoreeffect rain false` and `/flow shoreeffect evaporation false`. Splash, quit, keep a copy of `horizon-mod-data/flow/shore.bin`, reopen, play and quit. Run [the independent reader](../../tools/flow_water_check.py) on the second save with `--sealed-against FIRST_COPY`.

The first close-ups show narrow white streaks in the fall and triangular edges where the water climbs wet stone. The remote sites have working travel and terrain. Their full material and environmental treatment is still being developed.

## Two operators and a restart

The [fresh Alpha 3 comparison](alpha3-dedicated.json) uses the matching native client and dedicated server on stock Windows Horizon 66610a2. The [loopback test](../../tools/flow_loopback.py) checks that both load exactly one identical mod, starts an isolated server and connects two headless clients. It saves the counters and observed block volumes. This comparison predates the new shore simulation.

| Test | Observation |
| --- | --- |
| Submerged gate | The left tank started with 800 eighths. After opening, 400 remained on the left, 24 occupied the three gate cells, and 376 reached the right. Closing displaced the 24 and preserved all 800. |
| Protected feed | Both players reconnected and the server restarted. Both clients observed the spring. The second operator stopped the feed and reopened the gate. Both clients counted 1,092 eighths before and after closing. |
| Village | All three readers counted 4,488 eighths throughout. During the moving front the sequential client reads saw 648 and 662 eighths in the village. After closing both saw 720 there and 3,768 upstream. The structures matched the initial survey. |

The moving-front reads came from different ticks. The test establishes agreement on the total and on the final split. A synchronized latency test remains separate.

For an isolated repeat, prepare a test-only configuration directory with the accepted EULA, offline operator and whitelist records for `flowhost` and `flowguest`. Keep those files private. Use a fresh output directory. The runner forces loopback, two players, no remote console and a whitelist.

```sh
python tools/flow_loopback.py --server SERVER_EXE --client CLIENT_EXE --ctl HORIZON_CTL --config TEST_CONFIG --resources CLIENT_RESOURCES --output FRESH_DIR
```

Use `--showcase CascadeCove.zip` with the Cove client and server to run the [separate world checks](../../tools/flow_cove_server.py) instead. Alpha 3 has no showcase controls.

The new dedicated runner accepts `--permissions` with the showcase to exercise guest and operator access on a test copy. The integrated host test uses the pinned client's local-only setting. It opens no multicast announcement and connects a second local process, checks the two gates, disconnects and rejoins the guest.

```sh
python tools/flow_loopback.py --lan --showcase CascadeCove.zip --client CLIENT_EXE --ctl HORIZON_CTL --resources CLIENT_RESOURCES --output FRESH_DIR
```

## Water on blocks

Render packet version 3 uses two bytes per detached parcel for velocity and a volume class. Connected jets still use a lane and age. The packet also carries the most recent impact, so a shelf high above the pool can move the mist and sound source. The full storm fixture with 1,024 airborne parcels stays below 18,000 bytes. The new reader accepts version 2. Use the same gameplay build for all participants. The server saves full water accounts separately. The crest reading now measures water above a submerged bed relative to the sea level, excluding beads on cliffs.

The renderer joins neighbouring corners only across connected columns. A perched film and a pool below the ledge can now have different elevations and foam at the same horizontal position. The earlier [circuit](integrated.json) predates these changes. The new fall needs a fresh visual comparison.

The server counts 4,096 units per water block in an active shore. Use `/flow phases` to inspect beads, soil, groundwater, snow, slush, ice, vapor and pendant droplets. Use `/flow shoreeffect groundwater true`, `/flow shoreeffect snowmelt true` or `/flow shoreeffect freeze true` to enable the optional stores. Rain and evaporation can be changed independently, even with a different managed region selected. The material and local roof are sampled when loading the shore or changing a column.

The [contact model](../../flow/src/film.rs) and [save tests](../../flow/src/shore/codec.rs) run with the [surf tests](../../flow/src/surf.rs). All 16 passed in isolation. Glass kept a six-unit bead on the lip where stone released a drop. A ceiling condensed two units by tick 30, released three together at tick 40, and returned all three to the column. The test started with three units of vapor and had no rain. Freezing six units out of twelve left six salty units. Thaw and four units of snowmelt brought the total to sixteen.

The [independent reader](../../tools/flow_water_check.py) counted 15,715,841 units in liquid, 83,819 in flight, 12,286 held after an edit, seven in groundwater and eight in snow. The last two stores were seeded for the save test. The sum of 15,811,961 at step 142 matched the initial volume and all inputs and outputs. Version 2 can read a version 1 shore and refresh its material samples. An inconsistent phase count fails the load.

These results cover the simulated stores in the patch. The live appearance of beads, rain on a real roof and moisture after travel need separate in-game checks. Groundwater is local to the column and can seep to its neighbor. A continuous underground aquifer across the entire map remains open.

### Surface details and buckets

In wire version 2, a dry block carries a material code and four corner amounts in the bytes that wet columns use for velocity and mixing. A further four bits per cell indicate local freezing or snow. The [packet test](../../flow/src/shore/codec.rs) fills all 1,024 parcel slots and checks the decoded values and a maximum size below 18,000 bytes. All 17 isolated shore tests passed. The [shader](../../flow/assets/flow/shaders/pipeline/shore.wgsl) compiled with the matching Horizon bindings using Naga. Gameplay and Visuals remain separate packages. Clients and server in a gameplay session need matching versions.

On an enabled shore, hold a single plain empty bucket in the main hand and leave the offhand empty. Crouch and use it on water to draw up to 256 units per use. Stand and use the measured bucket in the patch to return that amount. A final dip can contain less. The [server interaction](../../flow/src/bucket.rs) checks build and interaction rights, the hand and the selected column before updating inventory. The measured item carries the amount and freshwater portion. Return it to the shore before using ordinary bucket mechanics or removing Flow. Keep it out of dispensers and crafting grids. The inventory path is under test.

## Repeatable footage and timing

For the Cove, `--split` adds two performance controls to the normal rotation. The **simulation** run keeps server physics and replication active and switches the client to stock graphics. The **geometry** run draws the same water with fixed light and no optical detail. Both must record a live curtain, continuing impacts, rain and network traffic. Use the **flow** run with the full presentation to judge play performance. Each window records its duration and the report rejects mixed settings. The raw clips and counters are independent evidence.

Open a fresh copy for each comparison. The [camera table](../../tools/flow_take.py) uses world coordinates and look targets so the same composition can be compared on stock, with Flow disabled and with each style. The first integrated trial showed continuous bright strands in the fall, a broad white patch at the rocks and little moving light below. Those observations set the following checks.

| View | What to follow at normal speed | Reference |
| --- | --- | --- |
| `channel`, `curtain`, `shelf` | A dark gap breaks up a strand. The sheet spreads after a rock intercepts it. A fresh drop lands below the shelf. Check that the splash moves with the contact. | [Symplect3D waterfall](https://github.com/tuzuminami/symplect3d/blob/main/docs/images/gallery/11-waterfall.jpg) |
| `crest`, `waterline`, `estuary` | A patch of foam wraps around a rock, leaving separated openings where the bed is visible. The bubbles thin and the wet mark remains through backwash. | [Symplect3D shoreline](https://github.com/tuzuminami/symplect3d/blob/main/docs/images/gallery/01-shoreline.jpg) |
| `below`, `impact` | Light moves across the stone under clear water. Bubbles should rise and expand under the fall, with quieter water farther away. | [Symplect3D submerged relief](https://github.com/tuzuminami/symplect3d/blob/main/docs/images/examples/clear-water-below.jpg) |
| `cliffs` | The silhouette of the same fall remains visible at a distance. Check seams at the banks and entry into the sea. | [Cove geography](../../Flow.md#39-cascade-cove) |

Flow uses its own implementation and the game's block materials. Compare motion and contact while keeping the Minecraft landscape and lighting fixed.

For footage, use a fresh copy of the world in a stock offscreen single-player instance. [The capture tool](../../tools/flow_take.py) asks Horizon to export the actual frames at a fixed rate. Begin with a few frames to check the view. Repeat in a fresh world with `--style stock` in an unmodified client. The `off` option disables the visual style in a gameplay client and keeps its physics.

```sh
python tools/flow_take.py --ctl HORIZON_CTL --socket ENDPOINT --name fall --view curtain --style smooth --frames 96 --fps 24 --report fall.json --disposable
```

Use `--style geometry` for an opaque view of the same Smooth vertices under fixed light. Compare `crest`, `curtain` and `shelf` with matching camera and quality. The capture tool checks the client's style, quality and optics setting before recording and restores all three on exit. The diagnostic keeps the moving mesh and detached parcels, hides mist and decorative bubbles, and skips the custom reflections and refraction passes.

For the dam, choose `--view dam --frames 144 --fps 24` and a new name and report. Start from two separate fresh copies. Use `--style stock` in the unmodified game with no mod and `--style smooth` in Flow. The tool checks the closed panel and 4,488 eighths of water upstream. After 24 submitted frames it opens the same 15 positions. Stock uses a normal fill command. Flow uses the showcase control and checks downstream arrival, the server total and independent block counts after the take and on closure. Stock has ordinary renewable water and falling blocks. The finite balance check applies only to Flow.

Run [performance comparisons](../../tools/flow_perf.py) separately. Each trial opens an independent process. Use `--preview` with a separate output folder for framing. Omit `--showcase` for the gate. Add it to measure the Cove from the same position in clear weather and rain. The harness copies a pristine world into every game, verifies impact and rainfall counters with Flow active and keeps recording out of timed trials. Use `--wasm PATH` only for the portable build. An absent tick-time measurement leaves parity unverified.

```sh
python tools/flow_perf.py --stock STOCK_EXE --mod NATIVE_EXE --ctl HORIZON_CTL --resources CLIENT_RESOURCES --root TRIALS --showcase CascadeCove.zip --count 5 --seconds 6 --raw
python tools/flow_report.py TRIALS/summary.jsonl
python tools/flow_samples.py TRIALS/summary.jsonl --write samples.jsonl.gz
```

[Check individual frames](../../tools/flow_samples.py) with `python tools/flow_samples.py TRIALS/summary.jsonl --read samples.jsonl.gz`. The gzip file contains one JSON line per timed window with the trial key and the original arrays of frame, CPU and GPU durations in milliseconds. The checker recalculates averages, percentiles, worst frames and the average duration of the slowest one percent of frames. Server tick summaries come directly from the server. The client does not supply a matching raw series of server ticks.

The [report](../../tools/flow_report.py) rejects mixed maps, graphics settings and duplicate runs. It reproduces the [Alpha 3 frame-rate results](../uncapped.md) from the [published samples](../alpha3/public-bench.jsonl). New performance results require the current build and fresh trials.

For the gate add `--control EMPTY_NATIVE_EXE --baseline ALPHA3_NATIVE_EXE` to include the no-listener build and the previous gameplay package in each rotation. For the Cove use the empty control alone alongside stock, disabled and active. Those executables need matching Horizon builds. Verify `preview.json`, the camera and the world before timing. Preview runs have no frame timer.

The integrated owner asks for the [last 100 server ticks](https://github.com/horizon-rust/horizon/blob/66610a21ef0f07dd79a9c333f58d96a10c3b4186/crates/horizon-gameplay/src/commands/misc.rs#L133-L149) after each frame sample. These are displayed percentiles, rounded by Horizon. The window ends near the end of the measured frames. A separate game clock check requires at least 105 elapsed ticks. A short window, missing feedback, or a rounded zero stock value leaves tick parity unverified. Use the English locale for this reader. No command traffic is generated by these queries during the frame timer.

## Showcase survey

[Terrain measurements](survey.json) · [Survey and clean export](../../tools/flow_showcase.py) · [Upstream integration](upstream.md)

The 440 saved chunks cover all eight main sites and the comparison lagoon. A ground sample at 20, 261, −180 stands 198 blocks above the sea. The waterfall lip is at 175 and the inlet at 63. The starting deck has two clear blocks above it. The closed Dam contains 4,488 eighths and the Laboratory contains 800.

The first camera path intersected rocks and trees on 66 of 832 ticks. The Stormbreaker viewpoint was inside the headland. The revised route passes a clearance check at the eye and eight surrounding points on every tick. It spends 73 ticks in water. All nine viewpoints are in air or water. This checks the generated terrain before changes from gameplay. A live camera run still needs to check lighting, motion, visibility and chunk loading.

To package the original world from scratch, install NumPy and nbtlib 2.0.4 and run the following in a clean source tree. The exporter accepts only the generator's ten outputs, checks the route and reopens every archived entry. It accepts no existing save as input for publication.

```sh
python tools/flow_showcase.py --package CascadeCove.zip
```

Unpack a fresh copy into a test instance's saves folder. The gate check visits the dam and the laboratory, opens and recloses both gates twice, checks the downstream water and confirms that permanent blocks away from the gate remain intact. Add `--observer-socket SECOND_ENDPOINT` for a second operator.

```sh
python tools/flow_cove_run.py --disposable --gates --ctl PATH_TO_HORIZON_CTL --socket ENDPOINT --out gates.json
```

## Recovering a stalled shoreline

The first Windows development client stalled at step 442 on a modified cove. The area spans 32 × 40 columns starting at −16, 63, −12. A protected fall starts at 0, 175, −11. A wall of 336 stone blocks was placed across the impact and the source and sea were switched off and back on individually. The original save was retained and its water data had SHA-256 `4fe76669074a2f13b267c68c7ca6a7631886b31128697890af01b9aab7eb43ae`.

The revised palette lookup and transactional rescan ran on a copy with the official 26.4.1 native SDK and client `66610a21ef0f07dd79a9c333f58d96a10c3b4186`. At step 457 the solver was active. The player removed the obstruction, inspected the impact, switched between stock and Flow surfaces, and checked the pool from below. The last read before shutdown was step 1,727 with no pending column or balance error.

## Closing the boundary

The test sums the counters again outside the game. One block is 4,096 units. Storage includes airborne and displaced water. The operator disabled the falling supply, swell, ocean exchange, rain and evaporation, splashed the closed pool and then reopened the feed and ocean.

| Step | Stored | Falling supply | Sea in | Sea out | Airborne parcels |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1,245 | 13,350,189 | 1,024,830 | 9,244,790 | 10,078,792 | 680 |
| 1,267 | 13,447,992 | 1,025,715 | 9,366,381 | 10,103,465 | 574 |
| 1,415 | 13,447,992 | 1,025,715 | 9,366,381 | 10,103,465 | 4 |
| 1,578 | 13,661,257 | 1,169,085 | 10,910,767 | 11,577,956 | 692 |

The closed period kept every unit. Impact events rose from 4,778 to 5,123 on restart. This test checks the accounting over a live interval. An edit adjustment changed while recovering the old save, so it cannot establish exact cross-version recovery. The old save also predates the nine-site world. Remaining issues include visibly straight crest segments, the menu drawing over its buttons, distant transitions, sound and multiplayer replication. This capped diagnostic session provides no FPS comparison.

## Repeating the checks

Generate a fresh world using Python with `nbtlib==2.0.4` installed. The destination must be new. Open the world with a gameplay build and a private Horizon control socket. For a world without showcase startup, issue `/flow shore -16 63 -12` then `/flow fall 0 175 -11` from the cove. Use a disposable world because the controller changes boundary and weather settings.

```sh
python tools/flow_cove.py PATH_TO_GAME_DIR/saves/CascadeCove
python tools/flow_cove_run.py --disposable --ctl PATH_TO_HORIZON_CTL --socket ENDPOINT --out cove-result.json
```

The independent public fork tracks upstream Horizon `33bb472d36d08b6a460b86ec57278cc46434f216` for this pass. The development client ran through the published SDK. No engine patch was required for this trial.

## Follow-up checks

[The independent save reader](../../tools/flow_water_check.py) counted 86,610 airborne and 457,304 displaced units at step 442. The saved file had all 1,280 columns flagged for a rescan after a master switch cycle. The next file closed at step 1,728 with 86,285 airborne units, none held and no pending columns. Both files balance internally. A closed restart is a stricter check because it forbids the edit counter changing.

```sh
python tools/flow_water_check.py AFTER/shore.bin --sealed-against BEFORE/shore.bin
```

The next development pass adds upper cliff collisions, body displacement and six positional audio channels. The isolated arithmetic tests intercepted all five jets 63 blocks above the pool, removed the bridge and retained the full volume. A footprint covering four columns raised the surface by 0.07 blocks in each. A larger footprint displaced more than four times as much water. Both scenarios balance after the splash.

Audio is generated locally as continuous mono PCM through Horizon's Ambient mixer. The waveform tests found bounded peaks and reduced high-frequency energy underwater for all six sources. This is a synthesis test. Mixer playback, world occlusion and perceived direction still need verification. Use `/flowmenu` → **Water settings** → **Details** → **Sound** or `/flowstyle volume fall 60`. Categories are `fall`, `surf`, `creek`, `spray`, `bubbles` and `rainfall`. Each accepts 0–100.

The development sources type-check against 66610a2 in both configurations. The gameplay manifest also fits `b7fad5b4222906033b3a3621924169e9256b1eee` according to the SDK compatibility checker. A source check does not test a rebuilt archive or the newer runtime.

## Continuing a dam beyond the player

The dam and the gate laboratory can keep separate finite volumes. Once surveyed, each can advance against its last known geometry while chunks are away. A loaded block edit takes precedence when the simulation reconciles the returning chunk. Displaced water that cannot yet find room stays in the reserve. A pending return blocks an unsafe region change. The save file keeps the previous world image alongside the pending state so a restart can distinguish delayed water from new player edits.

The isolated basin and hydraulics suite passed 11 tests. After 780 steps the offscreen case matched the continuously loaded control cell by cell across an intervening save. The weather estimate uses the last measured local conditions while away. This test covers the arithmetic. Chunk lifetimes, concurrent gate visits, multiplayer rejoining and disk writes in a live server require separate runs.

See the [integration log](upstream.md) for source revisions and the separate runtime pins.

## Reflections and lighting

The optional [lagoon pipeline](../../flow/assets/flow/shaders/pipeline/lagoon.wgsl) draws the same simulated surface as the portable shader. A client builds a local 64 × 64 height field from retained columns, with block map colors, biome water color and sky and block light. It updates eight rows at a time. The GPU buffer holds 86,336 bytes, including water composition, horizontal current and up to eight moving silhouettes. Low and Potato skip the buffer. Reflections are estimates. Overhangs, hidden faces, skins and reflected texture detail cannot be reconstructed from column tops and bounds.

The [shader check](../../tools/flow_shaders.py) combines each fragment with the actual types, helpers, bindings and entry points from the pinned Horizon revision. The optional lagoon, portable shoreline, general surface and example gauge all validated and translated to SPIR-V with Naga (WASI CLI 0.1.0). Horizon still checks driver support and frame cost independently.

```sh
python tools/flow_shaders.py new-scratch-folder
naga new-scratch-folder/lagoon.wgsl new-scratch-folder/lagoon.spv
```

The portable waterfall now stretches streaks using each parcel's gravitational travel time. Irregular edges and short crosswise ripples vary along the sheet. Breaking tips taper into their neighbors and cannot project a white breaking edge across a dry bank. Check these changes at normal speed with the current client before judging the result.

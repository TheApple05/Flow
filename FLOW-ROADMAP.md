# Flow development roadmap

[Product specification](Flow.md) · [Alpha installation and recovery](https://github.com/TheApple05/Flow/blob/flow/FLOW-GUIDE.md) · [Public releases](https://github.com/TheApple05/Flow/releases) · [Development history](https://github.com/TheApple05/Flow/commits/flow)

**[0.2.0-alpha.1 · Cascade Cove](https://github.com/TheApple05/Flow/releases/tag/v0.2.0-alpha.1)** · [Install the prerelease](FLOW-GUIDE.md) · [Waterfall and dam clips](flow-proof/cove/motion/README.md) · [Frame and tick results](flow-proof/cove/timings/README.md)

**In development · [Cascade Cove trials](flow-proof/cove/README.md) · [Current work](https://github.com/TheApple05/Flow/tree/develop/living-water) · [First circuit](https://github.com/TheApple05/Flow/tree/develop/cascade-cove)**

The [first packages](flow-proof/cove/packages.json) stalled at a saturated cliff. The [repair](https://github.com/TheApple05/Flow/commit/2676f816eb5a21794f4272f43737579490c6f505) passed [131 SDK tests](flow-proof/cove/unit-2676f81.txt) and [4,200 consecutive supply steps](flow-proof/cove/recovery.txt). The [game replay and two-player restart](flow-proof/cove/recovery/README.md) also passed. A full shelf catches the waterfall, but the overflow needs more continuous streams and the films need to reflect the color of the stone.

The [first combined development branch](https://github.com/TheApple05/Flow/tree/418ce105b803c2ede515c12a170dc6445f0eb751) includes [weather-fed springs](https://github.com/TheApple05/Flow/tree/develop/seasonal-springs), [boat dynamics](https://github.com/TheApple05/Flow/blob/develop/boat-dynamics/flow-proof/cove/boats.md), [sunlit shallows, foam and spray](https://github.com/TheApple05/Flow/blob/develop/sea-spray/flow-proof/cove/underwater.md) and [distant waterfalls](https://github.com/TheApple05/Flow/blob/418ce105b803c2ede515c12a170dc6445f0eb751/flow-proof/cove/remote-water.md). It passed 154 SDK tests. A [later combined build](https://github.com/TheApple05/Flow/tree/5eaa0f596fdcc0d306d431bb9d748c1c1e9c52ec) adds [overflowing shelves](https://github.com/TheApple05/Flow/blob/5eaa0f596fdcc0d306d431bb9d748c1c1e9c52ec/flow-proof/cove/spillways.md) and [distant geometry](https://github.com/TheApple05/Flow/blob/5eaa0f596fdcc0d306d431bb9d748c1c1e9c52ec/flow-proof/cove/ridge.md). The [wet bank candidate](https://github.com/TheApple05/Flow/tree/f89281e73b749e58efacbfe07ea90cbd0ae85b7c) passed [164 tests](flow-proof/cove/unit-f89281e.txt) on SDK `66610a2` with warnings treated as errors. These changes follow the first playable Cove package. Gameplay and timing on the wet bank candidate remain open.

The [first packaged showcase circuit](flow-proof/cove/integrated.json) ran on the stock native SDK. All nine locations, the camera tours and both gates worked. A midair shelf moved the waterfall impact by 63.44 blocks. The sealed restart kept 13,990,239 units. Renderer work, wider physics coverage, candidate multiplayer, installation and performance checks remain open.

The earlier 0.1.0-alpha.3 moved real water on stock Horizon. Its [dedicated two-player retest](flow-proof/cove/alpha3-dedicated.json) passed. Existing streams can drain and its FPS test failed. **Use a disposable save.**

[Evidence](#current-evidence) · [Five milestones](#delivery-plan) · [Performance](#m4-performance-throughout-development) · [Release checks](#m5-standalone-release) · [Future work](#future-work) · [Engine dependencies](#engine-dependencies) · [Revisions](#revision-history)

The next development build [preserves cutout plants inside the water](https://github.com/TheApple05/Flow/blob/f86858c2af4270b122593735e776efb1f992e25c/flow-proof/cove/vegetation.md) and [registers local preferences with Horizon](https://github.com/TheApple05/Flow/blob/97cbad27ca27c46d79d39e2ad0551eded29a0eaf/flow/src/surface/controls.rs). The [integrated gameplay source](https://github.com/TheApple05/Flow/tree/97cbad27ca27c46d79d39e2ad0551eded29a0eaf/flow) passed [169 tests](flow-proof/cove/unit-97cbad2.txt) with warnings treated as errors on official SDK `66610a2`. These include plant faces, panel layout and preset validation. [Gameplay and Visuals archives](flow-proof/cove/packages-97cbad2.json) matched their source. The [stock launcher built the client and dedicated engine](flow-proof/cove/launcher-97cbad2.json) on `b7fad5b` with identical mod digests. A [portable build](flow-proof/cove/portable-97cbad2.json) passed package checks on `66610a2`. The [native pool and server checks](flow-proof/cove/river/README.md) confirmed that the plant boxes are gone, three preferences survive a panel reopen and both observers see matching gate volumes. Two visible defects remain at the outlet and under the surface.

The next [experimental branch](https://github.com/TheApple05/Flow/tree/develop/breaking-crests) adds [wet footprints](https://github.com/TheApple05/Flow/commit/18a1b84e87ee38b9f70174b61870a472443b2a6c), [separate feeds at a confluence](https://github.com/TheApple05/Flow/commit/1904b4fa6f7451b6b36feb442746f5cddf29c6d7) and [finite parcels leaving a breaking crest](https://github.com/TheApple05/Flow/commit/3e84ffe6b555135906ff9c4c59019aedae2555f7). [Boundary and lighting changes](https://github.com/TheApple05/Flow/commit/66fa5ef0d723de2d3b003e9f25ee47860e4fa7bf) target the missing reservoir sides and underwater stripes. [Surface reuse](https://github.com/TheApple05/Flow/commit/83a55620e84aff194b4efcd187b4b2ccd7955b07) passed [190 SDK tests](flow-proof/cove/unit-83a5562.txt). The [paired CPU benchmark](flow-proof/cove/timings/mesh.md) reduced assembly time by 36–48% at matching geometry counts and digests. A [later camera change](https://github.com/TheApple05/Flow/commit/479174388b761b406867ddf7be7ddb86a09dc91c) rejects offscreen quads. The [portable archive](flow-proof/cove/portable-4791743.json) passed validation. The [optimized SDK suite](flow-proof/cove/unit-4791743.txt) passed 193 tests and [two native packages](flow-proof/cove/packages-4791743.json) matched the source. Measure frame time and compare visible geometry before retaining the optimization. The evidence below describes the version beside each test. These later changes are outside 0.2.0-alpha.1.

The public [first Cove release](https://github.com/TheApple05/Flow/releases/tag/v0.2.0-alpha.1) was downloaded without credentials. All 12 assets matched the tested bytes. The [verifier](tools/flow_verify.py) compared [221 source files and 44 gameplay files](flow-proof/cove/recovery/public-0.2.0-alpha.1.json) with the tag. The clean reinstall and gameplay check is separate.

[River life](https://github.com/TheApple05/Flow/tree/develop/river-life) extends the breaking crest experiment with [resistance from rooted plants and fish behavior](flow-proof/cove/habitat.md). The independent reader checked synthetic plant records on four existing saves. The [six-fish pool](tools/flow_habitat.py) needs a gameplay run. The branch follows Horizon through [#32635](https://github.com/horizon-rust/horizon/commit/fd3a69f4fb525bd93800ceb8a9c0668d6d9102b0) for shield state after eating. The released binaries retain their tested Horizon version.

## Next playable goal

Start with one rock shelf, one section of the main fall, a tide pool and the exposed and sheltered sides of the same outcrop. Keep the old basin and village fixtures as controls.

1. **Save a repeatable starting point.** Record the world recipe, source rates, gate state, tide, time, weather, camera route and input sequence. Capture stock Horizon, the alpha and the new candidate. Establish the empty native and disabled comparisons before attributing costs to water.
2. **Make one interaction convincing.** Let a swell meet freshwater, curl over the shelf, entrain bubbles and return as backwash. Follow one trail of foam. Wade into the pool. Move a rock and redirect the fall. The impact, current, sound, spray and wet line should move with it.
3. **Try to disprove the result.** Turn optical effects off. The water must still change shape and move objects. Close the feed and reconcile what remains. Check both players' views, inspect a submerged camera and time the same route with capture disabled. Keep the first side-by-side comparison with the rock pool reference.
4. **Keep the standalone path working.** Repeat the dedicated gate test with two clients using the public alpha 3 gameplay package as a baseline, then on the candidate. Label any capability that only runs in the experimental fork. Record its smallest missing stock interface and the test that will retire the dependency.

Expand to the rest of the watershed after this interaction works in play. Continue the performance and standalone checks through every milestone.

## Current evidence

The results below are attached to specific versions. [Original acceptance notes](https://github.com/TheApple05/Flow/blob/cee345f7529326978790393586b3f8c2cbfe93bf/flow-proof/coverage.md) and [test instructions](https://github.com/TheApple05/Flow/blob/cee345f7529326978790393586b3f8c2cbfe93bf/flow-proof/README.md) remain available. Counts in alpha measurements are **eighths of a block**. The new solver must exceed that precision.

| What ran | Observed result | Limit of the evidence |
| --- | --- | --- |
| [Native package circuit](flow-proof/cove/native/README.md) | Nine destinations, both tours, both gates, four spring rates, bucket, silt and a 99-cell shelf cleared. The independent reader reconciled 13,799,506 units at shutdown. | Installed native game on nightly `66610a2`. Visible edges near the fall, rocks and submerged plants remain. |
| [Portable recovery](flow-proof/cove/recovery/saved-water.json) | 2,054 steps, full spring rate after saturation, impact rose by 62.50 blocks and returned to the lower pool. | Stock Windows client. One saved patch on a new copy of the generated world. |
| [Dedicated recovery](flow-proof/cove/recovery/two-players.json) | 14,140,819 units through restart and release. Two players confirmed both gates. Remote lab ticks, rejoin and visitor permissions passed. | Two local clients. Ocean closed for the tray measurement. Remote water here refers to the managed laboratory. |
| [0.2.0-alpha.1 game and audio](flow-proof/cove/motion/README.md) | Matched 720p captures, 4,488 eighths at the village dam and directional audio under a 264-block barrier test. | Silent footage, separate stereo measurements. The regional water looks flat and the dive exposes blue blocks around submerged plants. |
| [0.2.0-alpha.1 frame and server costs](flow-proof/cove/timings/README.md) | The active native tank missed the FPS target by 24.74% closed and 22.66% opening. The Cove comparison adds simulation and geometry controls. | One device at 960 × 540 with the integrated server. Preserve water motion and levels during optimization. |
| [Cascade Cove circuit](flow-proof/cove/README.md#first-circuit-on-the-packaged-world) | Both control paths reached the nine sites. A 256-unit dip and pour balanced. The independent reader found the same total before and after restart. | Integrated server, audio disabled, capped Vulkan client. Wet edges and falling water still need visual work. |
| [Alpha 3 two-client retest](flow-proof/cove/README.md#two-operators-and-a-restart) | The server and both players kept the laboratory and village totals through a shutdown and restart. | This provides the earlier package baseline for the new controls. |
| [Alpha 1 basin](https://github.com/TheApple05/Flow/blob/cee345f7529326978790393586b3f8c2cbfe93bf/flow-proof/README.md) and [comparison](https://github.com/TheApple05/Flow/blob/cee345f7529326978790393586b3f8c2cbfe93bf/flow-proof/performance.md) | The packaged client kept 800 units through the gate test and reached 860 with 60 supplied. Development LAN and restart checks also ran. | The capped comparison cannot establish FPS parity. A jet cell was missing in one earlier restore check. |
| [Alpha 2 dedicated server](https://github.com/TheApple05/Flow/blob/cee345f7529326978790393586b3f8c2cbfe93bf/flow-proof/dedicated.md) | Two independent clients operated both gates. The dam retained 4,488 units and 730 remained downstream after closure. Rejoin, travel and restart agreed with the supply counts. Village solids stayed intact. | Loopback on one PC. When both players left, unloaded water paused. Retest the pair on alpha 3 and every release candidate. |
| [Alpha 2 hydraulic tests](https://github.com/TheApple05/Flow/blob/cee345f7529326978790393586b3f8c2cbfe93bf/flow-proof/dam/README.md) | Spring diversion, fixed ocean return flow, canal isolation, rain, pressure fountain and cross-chunk drop ran. A submerged pipe lifted 16 of 80 units to a collector. | Selected fixtures cover short distances. Long rivers, complete seasons and automatic preservation remain open. |
| [Alpha 3 gameplay](https://github.com/TheApple05/Flow/blob/cee345f7529326978790393586b3f8c2cbfe93bf/flow-proof/alpha3/README.md#public-download-verification) and [52 passing tests](https://github.com/TheApple05/Flow/blob/cee345f7529326978790393586b3f8c2cbfe93bf/flow-proof/alpha3/unit.txt) | The downloaded package conserved 4,488 through the breach and closure, left 720 downstream and reached 4,524 after 36 entered. A boat reached x = 5.83. Survival buckets, feather versus iron and a 6,776-unit underwater TNT test ran. | Transport and wave motion were observed. Full hull orientation, righting, blast pressure and drowning still need gameplay proof. The [dam clip](https://github.com/TheApple05/Flow/releases/download/v0.1.0-alpha.3/Flow-dam.mp4) plays sampled frames at twice capture speed. |
| [Alpha 3 hydrology](https://github.com/TheApple05/Flow/blob/cee345f7529326978790393586b3f8c2cbfe93bf/flow-proof/alpha3/README.md#natural-coast-and-persistence) | A registered real coast supplied 32 units. A closed canal held 29, with 11 displaced units across two locations saved and released after restart. Another test accounted for 40 liquid and 32 frozen units out of 72, plus separate recharge and seepage. | Coastal permission is tied to a coordinate. Disconnection after edits needs detection. Queues can stall or lose pending work. |
| [Alpha 3 distribution](https://github.com/TheApple05/Flow/blob/cee345f7529326978790393586b3f8c2cbfe93bf/flow-proof/alpha3/README.md) | All eight public assets matched SHA-256 on download. Two fresh Windows instances reused matching native build caches. A dedicated export reopened a save without clients. A stock client reopened a copy after removal. [Visuals joined a stock server](https://github.com/TheApple05/Flow/blob/cee345f7529326978790393586b3f8c2cbfe93bf/flow-proof/alpha3/README.md#server-without-flow). | Cold installation, additional platforms, two players on this dedicated build and other server implementations remain open. Disabling or removing Flow can change levels immediately. |
| [Alpha 3 uncapped comparison](https://github.com/TheApple05/Flow/blob/cee345f7529326978790393586b3f8c2cbfe93bf/flow-proof/uncapped.md#published-alpha-3) | **Failed.** Average FPS fell **25.16% closed** and **24.49% opening** against stock. Installed but disabled lost 22.96% and 21.35%. | Fifteen Windows RTX 3090 offscreen trials at 960 × 540 on a light workload. This does not predict other devices or isolate the solver's cost. |

**Alpha rendering.** The three [style captures](https://github.com/TheApple05/Flow/blob/cee345f7529326978790393586b3f8c2cbfe93bf/flow-proof/dam/README.md#local-styles) show a local overlay on the stock surface. The [client code](https://github.com/TheApple05/Flow/blob/flow/flow/src/surface.rs) limits the sample radius to 16 blocks and exposes Auto, Low, Medium and High. The six new graphics presets, six world modes and replacement renderer are design targets.

**Alpha operating limits.** Both regional and automatic simulation start inactive. One selected Overworld volume can contain up to 4,096 cells including solids. Separate automatic updates cover loaded areas and can stop at unloaded edges. Only air and simple water participate. Partial shapes act as walls. A full sealed region can fail to place displaced water. Check held reserves before removal. Preserve a whole-save backup.

**Installation.** Choose one [release asset](https://github.com/TheApple05/Flow/releases/tag/v0.2.0-alpha.1) for each instance. `Flow.hmod` uses the native launcher, `Flow-Portable.zip` holds the WebAssembly build and `Flow-Visuals.zip` is client-only. They share an ID. The native files are unsigned. Use the [guide](FLOW-GUIDE.md) and [checksums](https://github.com/TheApple05/Flow/releases/download/v0.2.0-alpha.1/SHA256SUMS.txt). Earlier gameplay packages could be rejected by a stock server even with simulation off.

**Repository check.** The [public tree check](tools/check_public_tree.py) permits the specific Flow-owned shader files. It still excludes private game assets. Check the full tree and the exact outgoing range for every publication.

## Delivery plan

| Milestone | State | Next decision |
| --- | --- | --- |
| [M1 · Water in Horizon](#m1-water-in-horizon) | [Cove boundary test passed](flow-proof/cove/README.md) | Can the same water break, rejoin, move a player and conserve volume in the first cove scene? |
| [M2 · Living worlds](#m2-living-worlds) | Partial regional tests | Can existing worlds keep their flows while players change them and leave the area? |
| [M3 · Gameplay and appearance](#m3-gameplay-and-appearance) | [Surface replacement in the cove](flow-proof/cove/README.md#recovering-a-stalled-shoreline), early interactions | Can players recognize each environment by its movement, light and sound on the same physics? |
| [M4 · Performance throughout development](#m4-performance-throughout-development) | Failed on the measured workload | Where does the cost occur, and can it be removed while preserving quality and timing? |
| [M5 · Standalone release](#m5-standalone-release) | Standalone prerelease | Does the exact public package pass the full set of checks on clean stock installations? |

The 41 rows inherit the full [design decisions](Flow.md). The final column describes one way to test each decision. **Partial** means a smaller behavior has evidence. **Open** means we need the full exercise. **Failed** records a measured miss. Links beside the status point to the closest test, capture or implementation. A passing unit test covers the behavior named in that test. A runnable tool describes a procedure until its results are published. M4, packaging, multiplayer, API design and save safety run alongside M1.

## M1 Water in Horizon

**Repeat the basin before changing the model.** Start at different levels with the feed off. Open a submerged gate. Confirm pressure-driven equalization, total volume and levels independently of the server counter. Close it, enable a protected waterfall and count its inflow. Let both operators open and close the gate. Unload, reconnect and restart. Retain the stock comparison, short gameplay footage and launcher-built client and server packages. Reuse the [basin](https://github.com/TheApple05/Flow/blob/flow/tools/flow_basin.py) and [two-player](https://github.com/TheApple05/Flow/blob/flow/tools/flow_pair.py) checks.

| Requirement | State | Evidence needed to close it |
| --- | --- | --- |
| [41 Architecture](Flow.md#41-three-layers-and-one-standalone-mod) | [Partial](https://github.com/TheApple05/Flow/blob/cee345f7529326978790393586b3f8c2cbfe93bf/flow-proof/alpha3/README.md#dedicated-export-and-master-switch) · [Package records](flow-proof/cove/packages.json) | Build the same scenario in the experimental fork and a clean stock instance. List every difference and its removal test. Keep reusable engine changes separate. |
| [37 Joint development](Flow.md#37-build-the-physics-and-the-experience-together) | [Partial · Paired captures](flow-proof/cove/motion/README.md) · [Performance](flow-proof/cove/timings/README.md) | For each material change, compare the same Cove run for motion, water balance, rendered quality, sound, player response, server agreement and cost. |
| [20 Primary scene](Flow.md#20-where-freshwater-meets-surf) | [Partial](flow-proof/cove/README.md) · [Shore tests](flow-proof/cove/isolated-splash.json) | Follow one freshwater plume through incoming surf, tidal pools, backwash and a second crest. Retain waterline and submerged views. |
| [21 Art direction](Flow.md#21-the-landscape) | [Partial](flow-proof/cove/native/cliffs.png) · [Site survey](flow-proof/cove/survey.json) | Show the forest, moss, mist and sharply cubic coast using ordinary lighting and default Minecraft assets with external shaders absent. |
| [39 Cove geography](Flow.md#39-cascade-cove) | [Partial](flow-proof/cove/README.md#showcase-survey) · [Camera endpoints](flow-proof/cove/unit-2676f81.txt#L96) | Survey the 150–250 block relief and main drop over 100 blocks. Traverse lake, valley, cliffs, caves, shelves, islands, beaches and deep water. Check playable building space. |
| [01 Hybrid geometry](Flow.md#01-continuous-surfaces-and-breaking-water) | [Partial](flow-proof/cove/README.md#closing-the-boundary) · [Shelf split and release](flow-proof/cove/unit-2676f81.txt#L101) · [Measured crest transfer](flow-proof/cove/crests.md) | Show calm surface, curling crest, separated sheet, droplets and reunion with optics disabled. Change an obstacle mid-flow. Check continuity and volume through both transitions. |
| [02 Water states](Flow.md#02-volume-motion-and-composition) | [Partial](https://github.com/TheApple05/Flow/blob/cee345f7529326978790393586b3f8c2cbfe93bf/flow-proof/alpha3/README.md#bucket-freezing-held-water-and-groundwater) · [Freeze, salt and thaw](flow-proof/cove/unit-2676f81.txt#L39) | Resolve a sub-eighth film and small displacement. Mix fluids of different composition, entrain air, settle mud and cycle water through freezing, thaw and vapor. Reconcile each store. |
| [04 Surface replacement](Flow.md#04-replace-the-water-surface) | [Partial · Plant artifacts](flow-proof/cove/motion/README.md#follow-the-waterfall) · [Plant cutouts](flow-proof/cove/vegetation.md) · [Cove masks](flow-proof/cove/unit-2676f81.txt#L129) | Capture matching banks, falls and underwater views. No tiled water showing through, double faces or cracks. Disable Flow and verify ordinary rendering returns. |

**First deliverable.** Publish the repeatable scene recipe, comparison clips at normal speed, water totals, timings and package compatibility. Keep the wider world under development while recording which parts of the Cove remain unfinished.

## M2 Living worlds

**Protect existing worlds before broad activation.** Start from copies of old generated terrain and player builds. Save a before-and-after source map, expected routes, storage, compatibility choices and rollback instructions. Prove an ambiguous fountain survives the preview unchanged. A depleted pool and a protected stream must be distinguishable after a restart.

Development builds include a [read-only supply preview and local exceptions](flow-proof/cove/supplies.md) and [two independently stored basins](flow-proof/cove/README.md#continuing-a-dam-beyond-the-player). The isolated graph and hydraulics suite passed 20 tests. The [two-tributary preview](flow-proof/cove/supplies.md#where-two-streams-meet) now recognizes a lower cave inlet feeding the same river and flags uncovered branches. Seven survey tests passed. The [live test](tools/flow_tributaries.py) still needs a game and restart. The server also samples partial collision shapes inside a managed region. [The live block matrix](tools/flow_apertures.py) covers flow across and along stairs, sills, waterlogging, fence posts and a rotating trapdoor. The [upgrade test](tools/flow_recovery.py) builds the [conversion scenario](tools/flow_review.py) in an older standalone client. It exercises a copy, hands water back to Horizon and tries the untouched backup in the original client. Check remote chunk lifetime and naturally generated sources separately. Keep broad automatic physics off on existing builds.

The [seasonal spring branch](https://github.com/TheApple05/Flow/blob/dc89242fbf521c7a6c82ffe2f99258cc99f35c42/flow-proof/cove/supplies.md#seasonal-springs) separates a protected dry flow from finite groundwater, saves the exposed soil and biome of each column, and adds independent flood and drought controls. Thirty isolated tests passed. Gameplay, migration and timing checks on this branch remain open. The first Cove package precedes these changes.

| Requirement | State | Evidence needed to close it |
| --- | --- | --- |
| [11 Persistent supplies](Flow.md#11-protect-the-supply-of-existing-flows) | [Partial](https://github.com/TheApple05/Flow/blob/cee345f7529326978790393586b3f8c2cbfe93bf/flow-proof/coverage.md#water-model) · [Legacy source migration](flow-proof/cove/unit-2676f81.txt#L7) | Test a natural spring, stream, river, cave flow, waterfall and player fountain through drought, diversion, damming, release and reload. Remove one protection independently. Confirm a drained pond stays empty. |
| [09 Small-scale water](Flow.md#09-water-smaller-than-a-block) | [Partial](flow-proof/cove/README.md#water-on-blocks) · [Roof drip](flow-proof/cove/unit-2676f81.txt#L38) | Let drops merge, run down a wall, cling to an edge, drip into a puddle and soak in or evaporate. Account for fractions retained, transferred and removed. |
| [22 Block contacts](Flow.md#22-contact-with-minecraft-blocks) | [Partial](flow-proof/cove/README.md#water-on-blocks) · [Slab and stair](flow-proof/cove/unit-2676f81.txt#L5) | Route water through the open parts of stairs, slabs, a fence and waterlogged shapes. Compare glass, soil, rock and leaves through wetting and drying. Inspect the last wave mark. |
| [10 Weather cycle](Flow.md#10-weather-and-the-water-cycle) | [Partial](https://github.com/TheApple05/Flow/blob/cee345f7529326978790393586b3f8c2cbfe93bf/flow-proof/alpha3/README.md#bucket-freezing-held-water-and-groundwater) · [Meltwater accounting](flow-proof/cove/unit-2676f81.txt#L37) | Run rain, runoff, saturation, groundwater recharge, seepage, snowmelt, evaporation, freeze and thaw. Compare soils. Trigger temporary falls and flood a valley. Toggle flooding and drought separately. |
| [29 Unloaded water](Flow.md#29-water-beyond-loaded-chunks) | [Partial](flow-proof/cove/recovery/two-players.json) · [Three-day control](https://github.com/TheApple05/Flow/blob/418ce105b803c2ede515c12a170dc6445f0eb751/flow-proof/cove/remote-water.md) | Release a dam and leave for several game days. Compare upstream storage, arrival time downstream, rain, lake loss and aquifers with a loaded control. Test split players, shutdown, queue saturation and recovery without forced loads. |
| [30 Compatibility](Flow.md#30-world-modes) | [Partial](https://github.com/TheApple05/Flow/blob/cee345f7529326978790393586b3f8c2cbfe93bf/flow-proof/alpha3/README.md#server-without-flow) · [Survey warnings](flow-proof/cove/unit-2676f81.txt#L127) · [Stock host](flow-proof/cove/motion/README.md#guest-on-an-ordinary-host) | Switch all six world modes on copies with farms, generators, elevators, fountains and redstone. Check migration warnings and owner choices. Confirm Visual Only preserves stock mechanics. |
| [31 Player control](Flow.md#31-building-and-controlling-water) | [Partial](https://github.com/TheApple05/Flow/blob/cee345f7529326978790393586b3f8c2cbfe93bf/flow-proof/alpha3/README.md#bucket-freezing-held-water-and-groundwater) · [Dip and mix](flow-proof/cove/unit-2676f81.txt#L18) | Use a fractional bucket, rain cauldron, finite sponge, piston, doors and trapdoors. Test creative brushes, source editing, boundary protection, inspections and operator permissions. Keep specialist machinery optional. |

### Hydraulic checks

| Test | Required outcome |
| --- | --- |
| Open ocean and canal | Exchange water both ways. Close the canal and then isolate the bay by editing terrain. Confirm that both trapped volumes become finite immediately and after reload. |
| Tower and sealed cave | Send water through a submerged passage and drive a fountain until the head drops. Open a cave below the reservoir, measure inflow and seal it again. |
| Displacement | Place and remove single blocks, fill a sealed space, unload it, then open a path. Reconcile held volume. Repeat with mass movement, a crater and several impulse limits. |
| Long river and dam breach | Reroute part of a river, flood a village, reclose the gate and follow the new downstream discharge. Keep buildings intact and the protected feeder running. |

For each run, record starting and ending storage, inputs, outputs, held volume and in-flight transfers. Count flow through a shared boundary once. Check independent block or sub-block samples against the solver. Publish precision and error bounds before testing. Check repeated cycles for drift. Start with the existing [hydraulic](https://github.com/TheApple05/Flow/blob/flow/tools/flow_living.py), [coast](https://github.com/TheApple05/Flow/blob/flow/tools/flow_coast.py), [automatic flow](https://github.com/TheApple05/Flow/blob/flow/tools/flow_auto.py) and [seasonal](https://github.com/TheApple05/Flow/blob/flow/tools/flow_seasons.py) fixtures.

## M3 Gameplay and appearance

The [shore contact experiment](flow/src/waders.rs) spends real water on drips and prints. It adds [world controls](FLOW-GUIDE.md#walk-out-onto-a-dry-bank) for drag, equipment and trails. The SDK type check passed. The walking, swimming, gear and saved-film unit tests passed in the [surface reuse build](flow-proof/cove/unit-83a5562.txt). The live bank walk still needs a run. This is later work than the first two Cove packages.

Finish the interactions together in Cascade Cove. Repeat them in the connected sites and in ordinary worlds. Save matching cameras at the shore, near the bed, behind the falls, on a boat and high above the coast. Compare real-time footage with stock and the [reference scenes](Flow.md#development-and-delivery). Mark different terrain, camera, speed or lighting explicitly. Include sound. A still cannot demonstrate a wake or the lifetime of foam.

### Motion and environment

The [isolated drop and impulse checks](flow-proof/cove/forcing.md) measured landings under gravity and crosswind, volume at eight supply rates, wave propagation and restart behavior. The [showcase controls](FLOW-SHOWCASE.md#change-a-waterfall) are available on the development branch. Repeat the comparisons in play and on both clients.

| Requirement | State | Evidence needed to close it |
| --- | --- | --- |
| [05 Character](Flow.md#05-a-place-has-a-history) | Open · [Calm water stays flat](flow-proof/cove/unit-2676f81.txt#L104) | Recognize creek, lake, swamp, river, fall and ocean from movement alone. Watch a gust pass, a sheltered surface settle completely and a muddy river clear. |
| [08 Shoreline](Flow.md#08-the-moving-shoreline) | Open · [Rebound and shore budget](flow-proof/cove/unit-2676f81.txt#L103) | Follow a wave around an island and through a gap. Inspect shoaling, curl, beach run-up, backwash collision, cliff spray, residual pools and a calmer lee. |
| [12 Waterfalls](Flow.md#12-waterfalls) | [Partial](https://github.com/TheApple05/Flow/blob/cee345f7529326978790393586b3f8c2cbfe93bf/flow-proof/README.md#observations) · [Wind and gravity](flow-proof/cove/unit-2676f81.txt#L108) | Compare a trickle, a broken stream and a heavy curtain. Vary height, feed, lip, rock and wind. Track plunge circulation, bubbles, undertow, mist, rainbows and changing impact sound. |
| [17 Extreme events](Flow.md#17-waves-surges-and-extreme-events) | [Partial](https://github.com/TheApple05/Flow/blob/cee345f7529326978790393586b3f8c2cbfe93bf/flow-proof/alpha3/README.md#public-download-verification) · [Wet pressure front](flow-proof/cove/unit-2676f81.txt#L53) | Compare TNT, a falling mass and a breach. Check interference, standing and rogue waves, tides, whirlpools, surge, valley amplification, seabed effects and conditional tsunami drawdown. Verify operator limits and disaster defaults. |
| [19 Living detail](Flow.md#19-life-and-small-disturbances) | Open · [Algae growth](flow-proof/cove/unit-2676f81.txt#L33) · [Heel and toe geometry](flow/src/shore/view.rs) · [Planted pool](flow-proof/cove/habitat.md) | Track debris in eddies, insects, drips, wet footprints, bent plants, fish wakes and schools, algae and disturbed bioluminescence. Change density and hardware settings. |
| [24 Whitewater](Flow.md#24-whitewater-from-impact-to-stillness) | Open · [Bubble rise and cutoff](flow-proof/cove/unit-2676f81.txt#L80) | Trace entrained bubbles to surfacing and foam. Follow filaments around a hull into an eddy until they fade. Track windblown drops to wet rock or secondary ripples. |
| [25 Atmosphere](Flow.md#25-water-and-air) | Open · [Mist and spray](flow-proof/cove/README.md#bubbles-and-waterfall-spray) | Compare fog at dawn and noon, rainbows from two viewpoints, forest mist in changing wind, steam at lava, cold condensation, frost and growing icicles. |
| [26 Spatial audio](Flow.md#26-sound-as-a-way-to-navigate) | [Partial · Stereo, wall and dive](flow-proof/cove/motion/README.md#listen-from-the-deck) · [Dive filtering](flow-proof/cove/unit-2676f81.txt#L97) | Find a hidden stream by sound. Approach a fall behind a wall, enter a cave and dive. Compare depth, stone, sand, gravel, weather, boats and blasts. Check category controls, variation and low-cost playback. |

### Optical comparisons

| Requirement | State | Evidence needed to close it |
| --- | --- | --- |
| [03 Styles](Flow.md#03-three-views-of-the-same-water) | [Partial](https://github.com/TheApple05/Flow/blob/cee345f7529326978790393586b3f8c2cbfe93bf/flow-proof/dam/README.md#local-styles) · [Style replay](tools/flow_take.py) | Replay Smooth, Realistic and Voxel with identical authoritative state. Compare each with the alpha and the intended visual reference. Confirm Smooth is the initial style. |
| [06 Procedural detail](Flow.md#06-procedural-detail) | [Partial](https://github.com/TheApple05/Flow/blob/cee345f7529326978790393586b3f8c2cbfe93bf/flow-proof/coverage.md#visual-and-numerical-references) · [World-space detail](flow-proof/cove/unit-2676f81.txt#L112) | Inspect a single block and a long coastal pan. Follow micro-ripples, bubbles, streaks and changing roughness without texture repetition or sliding. |
| [07 Color transport](Flow.md#07-color-that-travels-with-the-water) | [Partial](flow-proof/cove/README.md#color-and-water-samples) · [Silt settlement](flow-proof/cove/unit-2676f81.txt#L31) | Join a clear creek and muddy tributary. Track the moving boundary, mixing and settling. Compare mineral-rich lake, swamp, shallows, open sea and biome influence. |
| [23 Transmission](Flow.md#23-clarity-and-transmission) | [Partial](flow-proof/cove/README.md#color-and-water-samples) · [Layer sampling](flow-proof/cove/unit-2676f81.txt#L84) | Look down and then across the same surface. Vary thickness and turbidity. Capture a drop lens, thin curtain, backlit curling crest, aerated water and the dark ocean floor. |
| [13 Lighting](Flow.md#13-light-throughout-the-day) | [Partial](https://github.com/TheApple05/Flow/blob/cee345f7529326978790393586b3f8c2cbfe93bf/flow-proof/dam/README.md#local-styles) · [Cliff shadow](flow-proof/cove/unit-2676f81.txt#L92) | Track reflections of clouds, trees, structures, entities, torch and lava. Observe moving bed shadows, caustics, shafts, sunset, stars, moonlight and a lightning flash. |
| [18 Mood](Flow.md#18-atmosphere-changes-with-conditions) | Open · [Weather tint](flow-proof/cove/unit-2676f81.txt#L119) | Follow one calm lake from morning mist through a gathering storm and back toward stillness without changing presets. Include a sunny lagoon comparison. |
| [14 Immersion](Flow.md#14-crossing-the-surface) | [Partial](https://github.com/TheApple05/Flow/blob/cee345f7529326978790393586b3f8c2cbfe93bf/flow-proof/alpha3/README.md#natural-coast-and-persistence) · [Plume visibility](flow-proof/cove/unit-2676f81.txt#L93) | Hold the camera halfway through passing waves, dive into clear and muddy water, find a cave air pocket and resurface. Check pressure, visibility, sediment, distortion, bubbles, sound and optional camera drops. |

### Players, boats and controls

| Requirement | State | Evidence needed to close it |
| --- | --- | --- |
| [15 Bodies and items](Flow.md#15-players-mobs-and-items) | [Partial](https://github.com/TheApple05/Flow/blob/cee345f7529326978790393586b3f8c2cbfe93bf/flow-proof/alpha3/README.md#public-download-verification) · [Body crosses a jet](flow-proof/cove/unit-2676f81.txt#L67) · [Wet bank trial](tools/flow_waders.py) | Compare footsteps, swimming strokes, dives from two heights, mobs of different sizes and loads, iron and feathers. Test water shed on exit, wet gear, currents, wave lift, beaching, drag, undertow, drowning and blast pressure independently. |
| [16 Watercraft](Flow.md#16-boats-and-larger-vessels) | [Partial](https://github.com/TheApple05/Flow/blob/cee345f7529326978790393586b3f8c2cbfe93bf/flow-proof/alpha3/README.md#open-the-dam) · [Hull response](flow-proof/cove/unit-2676f81.txt#L43) | Steer, paddle, board, load cargo, surf, take water, spin, invert, right and recover a hull. Verify draft, bow wave, wake and both clients' view of passengers. Switch rocking, flooding, capsize and sinking separately. |
| [32 Configuration](Flow.md#32-settings-diagnostics-and-sharing) | [Partial](https://github.com/TheApple05/Flow/blob/cee345f7529326978790393586b3f8c2cbfe93bf/flow-proof/coverage.md#gameplay-and-rendering) · [World settings](flow-proof/cove/unit-2676f81.txt#L78) | Change an effect in the live preview, edit physics as owner, inspect a source and drainage route, view performance, export, import and reset. Reject unauthorized edits, including via presets. |
| [33 Interface](Flow.md#33-interface-design) | [Partial](flow-proof/cove/native/tour.json) · [Guide](flow-proof/cove/native/home.png) · [Native settings](flow/src/surface/controls.rs) | Have a new player choose a style through Horizon settings. Use the advanced graphs and collapsible tools to diagnose a flow. Return to a clear view with overlays hidden. |

### Multiplayer checks for every milestone

Run the same build in single-player, LAN and on a dedicated server with two real clients. Alternate gate operators and place players upstream, downstream and far apart. Compare server state with independent observations at matched times. Introduce latency, late join, reconnect, boundary crossings, unload, restart and crowded activity. Check prediction corrections, duplicate impulses, bandwidth, missed events and permissions. Repeat with different graphics tiers on the two clients. Separately verify that a cosmetic client respects vanilla or unsupported server water, commands and movement.

## M4 Performance throughout development

The [first portable interruption](https://github.com/TheApple05/Flow/blob/flow/flow-proof/cove/timings/README.md#portable-worker-stop) occurred during a terrain mesh build. A [development change](https://github.com/TheApple05/Flow/commit/38fb84f9765bfc854f4baf1082ece0c3b3ca8549) uses the six relevant block palettes to skip dry sections and caches neighbor reads inside each mesh build. The two focused tests passed. Check dry skips, new buckets, plants, unload and reload with `/flowstyle terrain` on native and WebAssembly, then repeat the matched timings.

**Target zero measurable regression against unmodified Horizon** in average FPS, frame times and server tick performance on every supported hardware tier. Start with the [existing protocol](https://github.com/TheApple05/Flow/blob/cee345f7529326978790393586b3f8c2cbfe93bf/flow-proof/performance.md), [raw alpha 3 trials](https://github.com/TheApple05/Flow/blob/cee345f7529326978790393586b3f8c2cbfe93bf/flow-proof/alpha3/public-bench.jsonl), [runner](https://github.com/TheApple05/Flow/blob/flow/tools/flow_perf.py) and [report tool](https://github.com/TheApple05/Flow/blob/flow/tools/flow_report.py).

| Requirement | State | Evidence needed to close it |
| --- | --- | --- |
| [27 Hardware scaling](Flow.md#27-graphics-and-performance) | [Failed · Native tank and waterfall](flow-proof/cove/timings/README.md) · [Profile matrix](tools/flow_perf.py) | Establish stock equivalence for normal play. Test Auto, Potato, Low, Balanced, High and Cinematic. Verify overrides and smooth adaptation under load. Report the explicit Cinematic cost. Preserve the same gameplay and recognizable water on minimum hardware. |
| [28 Distant water](Flow.md#28-from-a-rock-pool-to-the-horizon) | [Partial · Ridge geometry and packet size](flow-proof/cove/ridge.md) · [Chunk seam](flow-proof/cove/unit-2676f81.txt#L114) | Fly between the rock pool and mountaintop across Horizon LOD boundaries. Inspect connected rivers, waterfall mist, storm fronts, swells and reflections all the way to the horizon. Check both directions for seams, level jumps and popping. |

### Isolate the cost

The [empty native control](https://github.com/TheApple05/Flow/blob/cee345f7529326978790393586b3f8c2cbfe93bf/flow-proof/uncapped.md#empty-native-control) also measured over 20% below earlier stock means in a separate comparison. The stock nightly and native SDK have different build paths. Compiler settings, profile-guided optimization, allocation and linking remain possible factors. The empty control alone cannot identify the cause.

1. Compare stock, an empty native mod, Flow installed with simulation and rendering off, and Flow enabled. Use equivalent engine settings to isolate costs and retain the actual distributed stock binary as the player's baseline. Identify any difference between prototype and published packages.
2. Profile the largest reproducible cost. Separate loading, block access, solver, meshing, rendering, audio, server work and replication. Compare sparse and sleeping updates, adaptive resolution, shared results, CPU parallelism, optional GPU work and distant approximations under the same conditions.
3. Remeasure the strongest candidate, independently review promising gains and rerun correctness and visual comparisons. Keep the strongest verified implementation. Document a remaining cost even if it originates in an engine build. Continue while a materially promising option remains. A technical limit leaves the target open.

### Measurement rules

| Control | What to record |
| --- | --- |
| Conditions | Pin Flow, Horizon, SDK, compiler profile, device, OS, driver and settings. Match seed, save copy, water state, inputs, camera path, day, weather, view distance, resolution, duration and warm-up. Separate cold and warm behavior. |
| Coverage | Still tank, opening gate, idle land, dense moving water, the Cove, long rivers, large oceans, sustained flood, storms, TNT, travel and dispersed multiplayer. Cover minimum hardware, integrated graphics, typical and high-end devices, supported operating systems and a headless server. |
| Sampling | Use uncapped, rotated conditions and at least five fresh runs of each scene and mode per tested device. Keep unrelated load and recording out of timed runs. Publish raw samples, normal variance, paired differences and confidence intervals. |
| Predeclared thresholds | Use the existing equivalence bands of ±1% for average FPS and ±3% for 1% low FPS, p99 frame time and p95 server tick time. Require paired 95% confidence intervals inside the relevant bands for equivalence. Report improvements and regressions separately. |
| Other measurements | Record worst frames and spikes, tick rate, CPU and GPU time, memory and peak use, network traffic, interaction delay, event counts, water balance and visual fidelity. State what each measurement includes. |
| Decision | A frame cap, unresolved variance or missing measurements leaves parity inconclusive. Reject speedups from missed interactions, delayed floods, unstable surfaces or lost quality. Compare still water separately where stock and active water naturally diverge during play. |

Publish results per scene, hardware tier and package. List untested combinations. A target FPS setting, a good screenshot or one fast computer cannot establish universal parity.

## M5 Standalone release

Start building these interfaces during M1. Use the release candidate to demonstrate that all four API levels, the connected world and the independent mod work together.

[The three optional examples](flow-examples/README.md#verify-the-four-interfaces-together) passed stock SDK type checks. The [live add-on test](tools/flow_addons.py) compares gauge samples, applies a metered pump and a moving hull, checks that revoking access stops the extra simulation and collects a client view from underwater. The stock launcher built [one client with all four packages](flow-proof/cove/recovery/addons.json). The manifest gives Flow the same source hash as the standalone client. The [live add-on exercise](flow-proof/cove/motion/README.md#extension-test) passed on the first Cove prerelease. Repeat the checks on the next release candidate.

| Requirement | State | Evidence needed to close it |
| --- | --- | --- |
| [34 Developer integrations](Flow.md#34-developer-customization) | [Partial](flow-examples/tideglass/src/lib.rs) · [Three examples](flow-examples/README.md) · [Installed together](flow-proof/cove/motion/README.md#extension-test) | Load an external shader or environmental extension through documented hooks without modifying Flow. Remove it and repeat the full Cove scene with Flow alone. |
| [35 Flow API](Flow.md#35-flow-api) | [Partial](flow-examples/README.md) · [Hull input](flow-proof/cove/unit-2676f81.txt#L66) · [Write revocation](flow-proof/cove/motion/addons.json) | Publish versioned documentation and runnable examples for querying, physical interaction, presentation and new fluid algorithms. Exercise a custom hull or ballast, density layering and denial of unauthorized writes. |
| [36 Module boundaries](Flow.md#36-core-and-future-work) | [Partial](flow/src/api.rs) · [Dependencies](flow/Cargo.toml) | Run complete water physics with all optional modules absent. Prove a third-party extension can use the shared foundation. Track optional products separately. |
| [38 Connected world](Flow.md#38-one-connected-world) | [Partial](flow-proof/cove/README.md#showcase-survey) · [Dam and lab](flow-proof/cove/unit-2676f81.txt#L133) | Visit all eight named locations in one save. Restore each initial state and repeat its camera, weather, interaction and benchmark route. Recheck the same mechanics in ordinary worlds. |
| [40 Public showcase](Flow.md#40-a-separate-public-download) | [Partial · World download](https://github.com/TheApple05/Flow/releases/download/v0.2.0-alpha.1/CascadeCove.zip) · [Guide and routes](flow-proof/cove/native/tour.json) · [Anonymous download](flow-proof/cove/recovery/public-0.2.0-alpha.1.json) | Download the separate world. Run Explore, Cinematic, Experiment, Benchmark and Developer. Confirm the camera sequence is generated live. Start a normal world without the download. |

### Release checks

- [ ] **Freeze the candidate.** Record exact source, upstream, SDK and runtime revisions, dependencies, supported versions and platforms. Resolve every required item above with evidence. Keep incomplete builds explicitly labeled as prereleases.
- [ ] **Install independently.** Use the normal supported mod path on clean stock clients and a dedicated server, including a cold native cache. Require no custom engine, private patches, source checkout, unpublished dependency, external shader, extra block module or showcase save.
- [ ] **Repeat both defining scenes.** Play single-player and two-client multiplayer on the exact candidate. Open the village dam, watch the reservoir, boat, buildings and spring, reclose, leave, reconnect and restart. Compare the Cove at normal speed with stock and the reference. Verify unsupported-server cosmetics separately.
- [ ] **Recover safely.** Upgrade copies of old saves, inspect protected supplies and pending water, disable, re-enable, remove, reopen in stock Horizon and restore from backup. Check the client and server removal paths. Document irreversible world effects and version compatibility.
- [ ] **Publish reproducible evidence.** Include tests, source revisions, matched footage, hardware results, memory, tick timing, traffic, server agreement, water balance, reproduction steps and remaining limitations. Review artifacts for rights, private data and unintended files.
- [ ] **Release publicly.** Tag the tested Flow commit. Publish a GitHub Release containing `Flow.hmod`, a source archive, SHA-256 checksums, supported Horizon versions, install, update, migration, removal and recovery instructions, evidence and known issues. Label companion packages clearly. Offer the optional showcase separately.
- [ ] **Verify the handoff.** Download the public assets anonymously, verify checksums against the tested files and install the downloaded mod on another clean stock installation. Smoke-test gameplay and check public access. Return links to the repository, release, package, compatibility notes and proof with the exact revisions tested and any open criteria.

## Future work

These features remain outside the initial water release. Preserve the interfaces they need without delaying the core.

| Item | Delivery check |
| --- | --- |
| **Flow: Magma** | Demonstrate viscosity changing with temperature, flow, cooling, crust, a glowing interior and water contact. |
| **Flow: Engineering** | Demonstrate sluice gates, valves, pumps, pipes, a working wheel, reservoirs, drainage, irrigation, level and pressure sensors, flow detectors and automated redstone control. Repeat core hydraulics with the module removed. |
| **Flow: Elements** | Demonstrate fluids of different density, viscosity, heat, buoyancy and surface tension, including floating oil and configurable material or chemical interactions. |
| **Erosion and block damage** | Keep both off by default. Test opt-in dirt, sand and gravel erosion against configurable rates. Test weak blocks and resistance under strong currents independently. Verify builds remain intact with both options off. |

## Engine dependencies

Keep a working stock path and an isolated experiment for every missing capability. Publish a minimal reproducer, the affected Flow behavior, the verified substitute if any and the test required to remove each fork dependency. The alpha ran on stock Horizon with **zero required fork-only engine patches**. The following problems are still open for the expanded design.

| Need | Evidence at the current baseline | Next experiment and exit condition |
| --- | --- | --- |
| Full water geometry and scene optics | The [alpha shader](https://github.com/TheApple05/Flow/blob/flow/flow/assets/flow/shaders/pipeline/surface.wgsl) estimates light over stock water. The [documented pipeline](https://github.com/horizon-rust/horizon/blob/33bb472d36d08b6a460b86ec57278cc46434f216/docs/modding/src/how-to/client/render-pipelines.md) fixes the vertex stage and bindings. | Test supported fluid model overrides and draw paths first. Isolate any missing geometry, scene color or depth access. Retire a fork prototype only when stock can show a single replacement surface, correct occlusion, reflected geometry, refraction and a partial waterline. |
| Vessel orientation | The [rotation implementation](https://github.com/horizon-rust/horizon/blob/33bb472d36d08b6a460b86ec57278cc46434f216/crates/horizon-client/src/game/modding/native_entity_moves.rs) accepts yaw and pitch for selected targets. It lacks a boat branch and roll. Rider ejection cannot prove an inversion. | Test a supported pose and synchronization path. If insufficient, isolate a general entity capability. Repeat steering, roll, capsize, passenger and recovery checks on two stock clients. |
| Native runtime performance | [Disabled and empty controls](https://github.com/TheApple05/Flow/blob/cee345f7529326978790393586b3f8c2cbfe93bf/flow-proof/uncapped.md) show a large gap. Updating the mod alone does not rebuild the distributed native runtime. | Match toolchain, allocation, optimization and linking where possible. Measure the public runtime too. Close only with equivalent quality, verified timings and documented hardware scope. |
| Long-distance state and display | Existing catchments can sleep at a missing chunk. Busy queues can delay flow. The local surface has limited reach. | Test supported persistence, scheduling and LOD interfaces against a remote breach and a ridge-to-shore flight. Require bounded work, correct arrival and continuous appearance with no forced loads. |

## Keeping the record current

- At the start and resumption of work, every milestone, after relevant upstream merges and before releases, verify the live default branches, Flow integration head, upstream head, relevant PR commits and native SDK pin. Check for equivalent behavior already available in Horizon.
- Review changes to rendering, fluids, networking, entities, persistence, the launcher and mod APIs. Integrate on an isolated branch, resolve conflicts deliberately, run focused regressions and test the packaged mod on stock before promoting. Recheck upstream before publication. Never change a running benchmark's baseline.
- Preserve Flow work, published history and the last verified build. Retire overlapping code only after proving equivalence. Keep general engine fixes independently testable. Obtain explicit approval for any upstream submission.
- For each numbered decision, update the row with status, implementation commit, tested versions, observed outcome, evidence link, remaining gap and next action. Publish coherent changes to the public Flow repository throughout development and before handoffs. Verify remote commits and links.
- When blocked, record the smallest missing interface, access or evidence, a reproducible example and what still works. Continue other milestones where possible. Preserve failed and inconclusive results alongside successes.

## Revision history

### Source and runtime snapshot

The [client and dedicated server](flow-proof/cove/recovery/README.md) use the official SDK `66610a21ef0f07dd79a9c333f58d96a10c3b4186`. All three candidates passed the [API compatibility check](flow-proof/cove/recovery/compatibility.md) for `b7fad5b4222906033b3a3621924169e9256b1eee`. Upstream history through [the terrain return change](https://github.com/horizon-rust/horizon/commit/7debf4507a3e9ee30c9e022d95a97f5c2be665c3) is present in the source tree. See [the release review](flow-proof/cove/review.md) for unverified checks.

The table below records the **31 December 2026 planning baseline**. See the [live upstream integration record](flow-proof/cove/upstream.md) for subsequent changes and the [archive identities](flow-proof/cove/packages.json) for the exact runtime pin.

| Reference | Exact revision | What it establishes |
| --- | --- | --- |
| [Flow integration before the rewrite](https://github.com/TheApple05/Flow/commit/cee345f7529326978790393586b3f8c2cbfe93bf) | `cee345f7529326978790393586b3f8c2cbfe93bf` | Public `flow` evidence baseline |
| [Flow main and last integrated upstream](https://github.com/TheApple05/Flow/tree/b55a7229915369cf5f72fa45b8edf10171eeaf15) | `b55a7229915369cf5f72fa45b8edf10171eeaf15` | Horizon source ancestry of this Flow baseline |
| [Upstream main inspected](https://github.com/horizon-rust/horizon/commit/33bb472d36d08b6a460b86ec57278cc46434f216) | `33bb472d36d08b6a460b86ec57278cc46434f216` | 120 subsequent commits at inspection. Integration and runtime qualification pending. |
| [Alpha 3 tag](https://github.com/TheApple05/Flow/releases/tag/v0.1.0-alpha.3) | `c390d4f57993232934afe0ba56fac251f9b4dbcf` | Public package source |
| [Signed Horizon SDK](https://github.com/horizon-rust/horizon/releases/tag/sdk-66610a21ef0f07dd79a9c333f58d96a10c3b4186) | `66610a21ef0f07dd79a9c333f58d96a10c3b4186` | Tested stock Windows 26.4.1 nightly `nightly-2026-12-30-66610a2` |

### Upstream changes to test next

| Merged change | Commit | Check during integration |
| --- | --- | --- |
| [Boat width and passengers #32336](https://github.com/horizon-rust/horizon/pull/32336) | `e4130454b624cbcd10d1c398f74b97b2bf711081` | Check boarding and exit on resized hulls. Full roll remains open. |
| [Far terrain requests #32450](https://github.com/horizon-rust/horizon/pull/32450) | `5e0e6b2d22a733c5240eeb4515c28969cff4e014` | Repeat flights and boundary crossings. |
| [Shader readiness #32522](https://github.com/horizon-rust/horizon/pull/32522) | `571753f76c783c6069f100131c04967597cc0189` | Check startup and reload with a slow shader. The documented draw path still has fixed bindings. |
| [Rejoin and saves #32540](https://github.com/horizon-rust/horizon/pull/32540) | `2b6c91255aeafd8f8b4c391bb6b542c1a3fb27f3` | Reconnect during a flood and check saved state. |
| [SDK source splits #32304](https://github.com/horizon-rust/horizon/pull/32304) | `b7fad5b4222906033b3a3621924169e9256b1eee` | Verify a new native build and server export. |
| [Conditional declarations #32329](https://github.com/horizon-rust/horizon/pull/32329) | `38a47f0949af43bd857b8e5a1c7ce6a6fc96ef10` | Check the staged SDK against the mod's public interfaces. |
| [Staged SDK check #32330](https://github.com/horizon-rust/horizon/pull/32330) | `480e361470ab66448efc3bdc88307715a607fbdd` | Repeat cold client and server installs with the selected public SDK. |

### Earlier checkpoints

| Checkpoint | Source and evidence |
| --- | --- |
| Setup | First upstream lookup `a9595eebd18cc9e775a53171b5ce681069810837`. Work began at `73759eb175c3b6fb91acdf0f664287be52e1b7d7` after upstream advanced. |
| General capabilities | [Scheduled fluid ticks #31794](https://github.com/horizon-rust/horizon/pull/31794) at `b3cc7b17f3270723d7ed90ae2e3c53a913c58c36`, [registry indexing #32019](https://github.com/horizon-rust/horizon/pull/32019) at `50b99d440d77844658f4ce1c4294dda0b8fd6761` and [fluid model overrides #30715](https://github.com/horizon-rust/horizon/pull/30715) at `c911b0ee7e699d0cacafbd58f68b683f4551eb6f`. |
| First stock implementation | [Basin](https://github.com/TheApple05/Flow/commit/0abe783e4aeb5fbfa566e20b6b8268ef75189814) and [forces, weather and ocean exchange](https://github.com/TheApple05/Flow/commit/227afa013d01874e00cb385fa5fd6478aa76cd19) used the stock SDK. |
| [Alpha 1](https://github.com/TheApple05/Flow/releases/tag/v0.1.0-alpha.1) | `cf556b9ff2ed42b481572b85679b86ca3380475a`. [Download and comparison](https://github.com/TheApple05/Flow/commit/59f49d00d2efd1d1a2d39591760ceaba18500904). |
| [Alpha 2](https://github.com/TheApple05/Flow/releases/tag/v0.1.0-alpha.2) | [Gameplay source](https://github.com/TheApple05/Flow/commit/e3a81583c1bd2398f765edf2eb75d9109b130bc6) added event-driven catchments, four-phase sleep, server-owned reserves, hull motion, pressure fronts and a damped surface field. 40 automated tests passed. Released at `bdc937fb9f1c56653301c9f7257956afba901e05`. [Download verification](https://github.com/TheApple05/Flow/commit/9b6d364d3ffb59fb305156d2503214d74df6b6f3). |
| [Alpha 3](https://github.com/TheApple05/Flow/releases/tag/v0.1.0-alpha.3) | The [early renderer benchmark](https://github.com/TheApple05/Flow/commit/9ffbf73da5a8fd80e6f331f3a1ffd60838d2b879) used a selected region with automatic updates off. The [gameplay source](https://github.com/TheApple05/Flow/commit/403312a2796c0264bc304366f0e7691b93bff6d0) prioritized edited or moving tiles for four of five updates and added the separate visual distribution. [Public package measurements](https://github.com/TheApple05/Flow/blob/cee345f7529326978790393586b3f8c2cbfe93bf/flow-proof/uncapped.md#published-alpha-3) cover the released build. |

### Integrated source history

These upstream integrations preserved the Flow mod source and the runtime pin. They describe source history only.

| Horizon revisions included | Flow integration commit |
| --- | --- |
| `a37f5f3d8a87acb4f854ce895e72d15967beb567` | `9e7b5626ea60919f96d509c73f3c27ed9d9f9972` |
| `a7f300370f285a5aa0c2f00be90f52b9a212fb78` and `fbc79840a77ce5da368030e4471ab0f0b67fbfe0` | `85b259c60634bf10eee9f6094fb3c6c4bbcad175` |
| `44dece07deaeb5ab3f42e49e5b14a8defc1c5c03` | `05913b942b768dec0333ae7a4cab0dbeb569aa53` |
| `9110e00f5250bd0bbf66026dd92e354e7c4b0091` | `0c4b9c28ae90a3667a744079646d9fd4b28bd534` |
| `3309515b326f3555935ee5ada38884486d02abf1` and `b55a7229915369cf5f72fa45b8edf10171eeaf15` | `e64c6fdb5a0be26882e7b403f5f2b5dd9163f902` |

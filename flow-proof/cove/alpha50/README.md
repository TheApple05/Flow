# Flow 0.2.0-alpha.50 at Cascade Cove

[Gameplay source](https://github.com/TheApple05/Flow/tree/2db58b4887908c043017a7fe4754ba65f7d5a4e7/flow) · [Installation guide](../../../FLOW-GUIDE.md) · [Open the Cove](../../../FLOW-SHOWCASE.md) · [Roadmap](../../../FLOW-ROADMAP.md) · [Earlier field tests](../river/README.md)

## Public download

[Flow.hmod](https://github.com/TheApple05/Flow/releases/download/v0.2.0-alpha.50/Flow.hmod) · [Cascade Cove](https://github.com/TheApple05/Flow/releases/download/v0.2.0-alpha.50/CascadeCove.zip) · [Watch the clip](https://github.com/TheApple05/Flow/releases/download/v0.2.0-alpha.50/Flow-Cascade-Cove.mp4) · [All files and notes](https://github.com/TheApple05/Flow/releases/tag/v0.2.0-alpha.50)

The [tag](https://github.com/TheApple05/Flow/tree/fec5173fb7a0ec1b52c889129295cf7de4bf1ae4) and the [gameplay test revision](https://github.com/TheApple05/Flow/tree/2db58b4887908c043017a7fe4754ba65f7d5a4e7) share Git tree `2e7bc0d121f3304197c066b27fd6c68d004ef939` under `flow/`. The later revision includes the test results, guides and the replay tool.

GitHub reported the expected size and SHA-256 for each of the ten uploaded files. Downloading all ten without an account returned 139,281,116 bytes. The [verification report](public.json) matches the pre-upload report byte for byte. The [verifier](../../../tools/flow_verify.py) compared 563 files in the source archive with Git, including 80 gameplay files. It checked the native archive and client-only variant, wire layouts, metadata, guides and showcase. Compare `Flow.hmod` with SHA-256 `5a255e8251df3dc15dac675efae2e345cda35ad74285915f917cd734e727d961`. The [checksum file](https://github.com/TheApple05/Flow/releases/download/v0.2.0-alpha.50/SHA256SUMS.txt) itself hashes to `d9b31c9c7dbd847dc9006db1a874d7645e2e063911576caa4fa0a909f0ea8a4f`.

## Rebuilding the public package

On a separate Windows x86-64 installation of Horizon launcher 0.2.178, we used the [public download](#public-download) and a new launcher directory with an empty native cache. The launcher downloaded the stock nightly, fetched its own compiler and built only Flow. The game resources came from an existing prepared copy of the same 26.4.1 installation. This exercise covers the native installation path. Account sign-in and resource preparation remain separate steps.

| Target | Launcher build time | Expected source | Missing mods |
| --- | ---: | --- | ---: |
| Client | 97 seconds | matched | 0 |
| Dedicated server | 86 seconds | matched | 0 |

Both [build records](download-build.json) report `0632bb989214233e82dcd837950a521c15d97d02` for Horizon and `8c7097f47e4831a6e81b59158e1dbfcdddf7fde0971fb771246ba9c92dfd3714` for the native source. A second instance installed the release with `mods add-github`. Its stored package, release tag, commit and checksum matched the public files.

Compare the **downloaded archive** to the release checksum. The [compiled DLLs](native-comparison.json) from the original test and the independent rebuild differed in size and in multiple sections, including code. The cause remains unknown. The build records establish the same input revision. They do not establish byte-for-byte reproducibility.

### Restoring held water and removing Flow

[Two-client readings](stock-return.json) · [Recovery procedure](https://github.com/TheApple05/Flow/blob/6adcaa80ad0f799f2aa66a18b57db60bcab8be13/tools/flow_recovery.py#L355) · [Runner](https://github.com/TheApple05/Flow/blob/6adcaa80ad0f799f2aa66a18b57db60bcab8be13/tools/flow_loopback.py)

The rebuilt download ran on a dedicated server and two clients. In an ordinary test world, the host boxed in three full cells at Y 179, Z 0. The source at X 12 stayed under Horizon’s control. A block displaced the water at X 15. The server saved the world with the water still trapped. We copied the entire stopped world, checked its contents against the original, then started the copy.

| Stage | Full cells at X, agreed by both clients | Water in blocks, eighths | Held eighths |
| --- | --- | ---: | ---: |
| Before placement | 12, 15, 19 | 24 | 0 |
| Sealed and after restoring the backup | 12, 19 | 16 | 8 |
| Opened X 16 and woke X 15 | 12, 16, 19 | 24 | 0 |
| Disabled and re-enabled | 12, 16, 19 | 24 | 0 |
| Reopened in stock Horizon | 12, 16, 19 | 24 | Flow absent |

A separate read of the saved file found one full block held at X 15 and one full block managed at X 19. After reopening, the only exit was across a chunk boundary. Flow returned the trapped block once. After disabling, the guest saw Horizon ownership at X 16. Enabling Flow again left that cell with Horizon.

We disabled Flow again, stopped the server, checked that the reserve file was empty of entries and opened another copy using the stock executable for the dedicated server and both players. Both players saw the same three full cells. Removing the stone floor at X 16 left a source above and produced falling water below on **both** clients. The checksums of the two stopped copies were unchanged. Stock water can spread once ownership changes. This test only covers removing Flow after the reserve has drained.

To repeat, run the linked runner with `--recover-to-stock <stock-client>`, the rebuilt native client and server, a disposable session and the matching exported resources. Use the stock client from the same nightly. Keep your existing worlds separate.

### Playing the fresh download

The first attempt to start directly from a copied resource directory stopped with Horizon exit 78. The launcher had no registration for that copy. The offscreen test used the official server export's 26.4.1 resources with matching game and asset manifests. The client remained the one built by the launcher from the anonymous download. The separate GitHub instance refused a command-line build without a new native-code grant. That refusal is expected. Its install receipt proves package selection only.

[Game and save readings](download-play.json) · [Channel at the foot of the fall](download-channel.png) · [Conflicting gravity change](download-conflict.png)

The [field guide](../../../tools/flow_visit.py) reached all nine destinations at 1024 × 576. Holding the graph still let the water advance from step 517 to 620. The editor applied 110% gravity. It reloaded a competing change at 102% and restored 100%. The [independent save reader](../../../tools/flow_water_check.py) found 100% gravity and exactly 14,158,840 water units at step 2,040. Starting storage of 13,070,336 plus 1,805,400 from the spring and 17,984,906 incoming from the sea, less 18,701,802 outgoing, gives the same total.

### A chest boat on the spillway

On a fresh copy the operator summoned one oak chest boat on the gravel at (−96.5, 66.1, 18.5). The camera looked down from (−91.5, 70.4, 24.5). The operator opened the gate, waited 12 and then 38 ticks, closed the gate and waited another 62 ticks. Server queries, client reads and screenshots took additional ticks. The table records the observations in order.

| View | X | Y | Z | Yaw | Downstream eighths | All eighths |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [Closed](download-dam-before.png) | −96.50 | 66 | 18.50 | 0° | 0 | 4,488 |
| [First water](download-dam-early.png) | −96.50 | 66 | 18.50 | 0° | 91 | 4,488 |
| [Open](download-dam-late.png) | −92.19 | 66 | 20.04 | 0° | 332 | 4,488 |
| [Closed again](download-dam-after.png) | −89.75 | 65 | 23.27 | 0° | 346 | 4,488 |

The boat moved 6.75 blocks downstream and 4.77 across. Its heading stayed fixed. The client found no changes in the 1,186 monitored solid blocks outside the gate plane. The first rush still has rectangular edges where it drops. Distinguish this regional simulation from the higher resolution falling water at the Cove.

### Violet squares below the surface

In the [first view](download-window-all.png), a conspicuous violet square sits near the centre of the distorted reflection. With [minimal particles](download-window-minimal.png) it disappears. When [all particles return](download-window-restored.png) the squares reappear elsewhere. These three views used one camera at (2.5, 59, 17.5) looking toward (1, 65.5, 14) in clear weather at noon. We allowed 95 game ticks after each change and restored the original particle setting on exit.

To locate these marks, count pixels with red below 115, red and green within 16 of each other and blue at least 30 above both. The counts were 461, 0 and 325. The water kept moving, so this diagnostic alone cannot identify a particle type. [Stock underwater particles](https://github.com/horizon-rust/horizon/blob/0632bb989214233e82dcd837950a521c15d97d02/crates/horizon-client-render/src/particles/motion.rs#L47-L52) use a similar violet. Preserve spray and real bubble trails when testing a narrower change.

## Source and tests

The checkpoint uses an independent copy of [the public world](../world.json) on Windows x86-64. The SDK in the mod manifest is [66610a2](https://github.com/horizon-rust/horizon/releases/tag/sdk-66610a21ef0f07dd79a9c333f58d96a10c3b4186). The target game is Horizon 26.4.1 nightly [0632bb9](https://github.com/horizon-rust/horizon/tree/0632bb989214233e82dcd837950a521c15d97d02). The [upstream ledger](../upstream.md) tracks development separately.

| Revision | SDK tests | Observation |
| --- | ---: | --- |
| [79bf201](https://github.com/TheApple05/Flow/commit/79bf201917a5a7e7a107e8754352fd646355e2f2) | 287 passed, 2 failed | The packet size assertion missed a 24-byte sea header. A comparison against single-precision rounding failed at the predecessor of 0.5. |
| [64b6d0f](https://github.com/TheApple05/Flow/commit/64b6d0fa2c378a3c5f4340fef4c0a329577ff8ae) | 288 passed, 1 failed | The two-landing packet added 19 bytes on both ocean and inland water. The optimized reference still called `roundf`. |
| [2db58b4](https://github.com/TheApple05/Flow/commit/2db58b4887908c043017a7fe4754ba65f7d5a4e7) | [289 passed, 0 failed](unit.txt) | The independent table of half-step boundaries and all other regular checks passed. The opt-in mesh benchmark has its own timing requirements. |

The [Windows probe](rounding.txt) returned 1 for `0.49999997.round()` on this toolchain. The table checks both sides of every threshold, plus 65,536 combinations of foam, motion and composition. Only tests changed inside the mod after the first run. The [renderer](../../../flow/src/shore/view.rs) still uses integer half steps. An exact tie rounds up and the previous representable input rounds down.

The [landing test](../../../flow/src/shore/codec.rs) verifies the sea header, lane mask, unchanged underlying payload, both landed positions and a bounded fallback for a full message. The shader receives the landing elevation only on the built-in Realistic curtain. Missing observations use the reserved code 255. The [material](../../../flow/assets/flow/shaders/pipeline/shore.wgsl) derives breakup from fall speed and height above that contact.

For this checkpoint the map stays at the original public hash. In the [960-chunk geography experiment](../river/README.md#what-changed-at-long-distance), the revised approach camera showed the cliff and the saved water balanced. The view from 340 blocks out still showed large dark steps in the bay.

## Installed from the mod archive

The [gameplay package](native.json) contains 82 entries. All 80 source, manifest and asset files correspond to revision [2db58b4](https://github.com/TheApple05/Flow/tree/2db58b4887908c043017a7fe4754ba65f7d5a4e7/flow). The SDK generated the usage and layout files. The separate [client-only archive](visuals.json) passed its package check with 24 entries. The example add-ons stayed out of both.

* Native `Flow.hmod` · 436,926 bytes · SHA-256 `5a255e8251df3dc15dac675efae2e345cda35ad74285915f917cd734e727d961`
* [Stock launcher build](install.json) · Launcher 0.2.178 compiled the reviewed, extracted mod into a fresh instance on `nightly-2027-01-01-0632bb9`, then exported a separate server. Both native manifests named only Flow 0.2.0-alpha.50, with identical source hashes and no skipped mods. The launcher already had the prebuilt game and toolchain available.
* The archive hash verifies the download. The launcher's source hash identifies the inputs after extraction. They cover different bytes.

These game runs use the offscreen renderer and disposable worlds. The launcher reported missing optional language and sound assets. Audio output is disabled during these checks. See the [earlier stereo evidence](../river/README.md#sound-behind-a-wall-and-under-leaves) for what was measured on alpha.26.

## From the channel

| [Alpha.36](previous.png) | [Alpha.50](realistic.png) |
| --- | --- |
| ![Straight silver streaks below the rock face](previous.png) | ![Clearer openings in a broken curtain above the pool](realistic.png) |

The same eye looks upstream in [the earlier build](../river/matched36.json) and [this run](views.json). Different launches reached different water steps. The bright, almost parallel threads give way to broader openings through which the cliff is visible. Realistic still looks close to Smooth from the channel.

| [Smooth](smooth.png) | [Voxel](voxel.png) | [Geometry](geometry.png) |
| --- | --- | --- |
| ![Smooth curtain](smooth.png) | ![Blocky curtain](voxel.png) | ![Unshaded geometry](geometry.png) |

### Five camera returns

On a fresh world, run [the camera route](../../../tools/flow_coast_views.py) with `--study`. Each row holds one server state and one received water packet through all five changes. The counts below refer to local shore quads. Check the [last Smooth view](channel-smooth-return.png) against the first.

| Camera | Server step | Client packet | Smooth | Realistic | Voxel | Geometry | Smooth again |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| [curtain](curtain-realistic.png) | 202 | 202 | 2,236 | 2,414 | 2,235 | 1,902 | 2,236 |
| [channel](realistic.png) | 335 | 334 | 2,381 | 2,559 | 2,383 | 1,920 | 2,381 |
| [crest](crest-realistic.png) | 467 | 466 | 2,318 | 2,496 | 2,318 | 1,871 | 2,318 |
| [estuary](estuary-realistic.png) | 599 | 598 | 2,233 | 2,411 | 2,234 | 1,999 | 2,233 |
| [window](window-realistic.png) | 730 | 730 | 2,166 | 2,344 | 2,165 | 1,943 | 2,166 |

The initial and final Smooth counts agreed in all five cases. Server values stayed unchanged through each style cycle. The spring then supplied water for 28 measured steps per camera with zero balance error. The stopped save independently decoded at step 759 with 13,649,369 units. The clients' effect clocks keep running during a hold, so equal counts do not guarantee identical pixels.

Two visible limits remain in the [view up through the pool](window-realistic.png). A few purple squares cross the water and a broad turquoise band covers the lower field. This run does not identify the owner of the squares.

## Putting a shelf under half the fall

| [Shelf at Y 125](split-shelf.png) | [After removal, from the pool](split-released.png) |
| --- | --- |
| ![Part of the fall strikes the gold shelf while the rest continues down the cliff](split-shelf.png) | ![The full width reaches the pool again](split-released.png) |

The [split test](split.json) starts with a clean copy, normal gravity, waves and tide disabled and precipitation and evaporation paused. Use `--split` on the [camera route](../../../tools/flow_coast_views.py). A temporary gold shelf extends from (−5, 125, −10) to (−1, 125, −2). The same five lanes report contacts throughout.

| Step | View | Vertical span of contacts in blocks | Plume groups | Visible mist quads |
| ---: | --- | ---: | ---: | ---: |
| 190 | From above, before the shelf | 0.94 | 1 | 0 |
| 334 | On the shelf | 63.92 | 2 | 3 |
| 367 | [Lower pool](split-pool.png) | 63.45 | 2 | 5 |
| 398 | [Mist turned off](split-without-mist.png) | 62.98 | 0 | 0 |
| 553 | Shelf removed, mist restored | 0.47 | 1 | 8 |

The upper plume lies on the new surface. The second group remains at the pool and can be outside the camera frustum. Turning the effect off left both physical landings in place. Over 363 steps the spring added exactly 321255 units, or 885 per step. The reported balance error stayed at zero. This is a live check of the waterfall, without a frame-rate claim.

## Recovering the stranded boat

| [Overturned](inverted.png) | [Upright](after-attempt.png) | [After boarding](boarded.png) |
| --- | --- | --- |
| ![The keel is above water](inverted.png) | ![The chest is above water again](after-attempt.png) | ![A player seated with most of the boat hidden](boarded.png) |

On the [original run](../river/README.md#following-the-rail-as-the-boat-moves) a click aimed at the old position missed the moving hull. The [recovery run](righting.json) starts with the stopped alpha.29 save copied to an isolated alpha.50 dedicated server. Both clients saw 180° roll, a shut boarding gate and 50% cargo on the server. The boat had moved by the time the player approached.

The [recovery tool](../../../tools/flow_boats.py) reads the actual entity position, points the eye at the hull and uses the stock right-click input. The hand was empty and the click came from 1.52 blocks away. The arm swung once. The local client reported 91° during the turn. The boat settled at 5° and retained the same cargo. The test then used `/ride` to mount the player. Draft rose from 213 to 255 mm. Stored water stayed at 13,703,849 units with no error.

Righting worked. The final boarding view hides most of the hull below the visible waterline. This replay does not test a second right-click to board.

## Walking onto the bank

The [two-player trial](swimmers.json) repeated after both players reconnected to the same running dedicated server. The two clients began together, one carrying extra weight. Only that player received ballast. Switching drag and equipment effects off independently removed the corresponding resistance. On land both values were zero for both clients.

| Run | New swimming strokes | New strides on exit | Drips on exit | Wet prints on exit | Water carried at the end |
| --- | ---: | ---: | ---: | ---: | ---: |
| First | 8 | 13 | 4 | 4 | 0 |
| Rejoined | 6 | 15 | 14 | 6 | 0 |

The [test](../../../tools/flow_waders.py) teleports between the deep swimming and shallow walking fixtures. The armored player then walks and jumps onto dry stone while the second player observes. Both exits drained the eight units carried from the shallow section. The laboratory retained 2,379,776 units with zero error throughout the sampled states.

## The guest operates the gates

On the [integrated LAN test](lan.json) a second process joined, operated the gates with the host, left and returned. Each server sample counted 4,488 eighths at the village and 800 in the sealed lab. The two clients saw 650 and 664 downstream during the second discharge. Both saw 679 on closure. Both saw 164 on the lab's final division. The lab still contained 800 after the guest returned.

The shore continued while both gates were exercised. At step 1,110, starting water (13,070,336) plus spring supply (982,350) and coastal input (9,987,889) minus coastal output (9,895,126) gave 14,145,449 units. The measured store agreed exactly. Both clients ran on the same PC.

## Dedicated restart

The [standalone server](dedicated.json) used a fresh copy of the same world. The lab advanced from step 99 to 199 with the players away. The report counted 3 reunions by the time both clients returned after restart. The two operators agreed on all eight gate readings and retained all 4,488 eighths in the village and 800 in the lab.

A raised stone tray caught 108,837 fresh units in 63 cells. Both clients, the stopped save and both returning clients agreed on the contents. The sealed shore held 14,202,020 units. Removing the tray left zero units above it and preserved the total. The source then restarted.

The guest received no samples from the host's timing trace. Revoking operator status stopped new guest samples while the host continued recording. The guest could switch to Voxel locally but could no longer stop the waterfall or change gravity. With permission restored the guest changed gravity from 100 to 110 percent and restarted the graph. The test restored 100 percent gravity, stopped both traces and tested switching the spring off and on.

## Ten seconds in Cascade Cove

| [Realistic · looking up the channel](movie-channel.png) | [Smooth · village flood](movie-dam.png) |
| --- | --- |
| ![The curtain separates above the pool](movie-channel.png) | ![Water leaves through the open panel and spreads across the path](movie-dam.png) |

The [game export](takes.json) runs at 24 frames per second, 1280 × 720, High, clear noon. The initial four seconds show the current flowing past both sides of the central rock. The camera cuts to the village where the gate opens at five seconds. At the end of the clip 457 eighths had passed downstream. The operator closed the gate after recording, with 471 eighths downstream and the same total of 4,488.

The [file record](clip.json) gives the H.264 checksum, captions and cut times. All 240 frames decoded with 1/24 second spacing. Each shot uses consecutive in-game frames. The clip is silent. Export cadence does not measure game performance.

## Sea crossing and waterline

| [Above](plane-high-realistic.png) | [Level](plane-level-realistic.png) | [Under](plane-under-realistic.png) |
| --- | --- | --- |
| ![Pale straight edges on either side of the central swell](plane-high-realistic.png) | ![The wave rises above the camera](plane-level-realistic.png) | ![A flat blue band below the surface](plane-under-realistic.png) |

On the [offshore route](coast.json), replacing the full width of the fourth water row with a wall took the incident strip from 336 quads to zero. Removing the wall [restored all 336](offshore-reopened.png). Turning the tide off took the count to zero. After re-enabling it and moving the camera to the waterline, 217 offshore quads were visible. These counts describe the drawn swell. A separate pressure and connectivity test is needed for a sealed bay in an ordinary world.

The shore continued for 286 measured steps. All 12 crossings, covering four eye heights and three views each, held water packet 478 at server step 480. After release the simulation advanced 22 steps. The stopped save decoded at step 503. The measured 13,948,647 units equal the starting 13,070,336 plus 445,155 from the spring and 5,630,175 from the sea less 5,197,019 sent back.

The camera test still shows straight pale strips beside the swell and a broad blue band underwater. Smoothing the join and matching the submerged light remain open.

## Upgrading a copy

The [recovery check](upgrade.json) started with the public alpha.1 on its original nightly `66610a2`. We made a test world with a protected fountain, stream, gated basin and spring. Horizon in the new instance offered to back up the save. All 27 entries matched the stopped world byte for byte, excluding the session lock.

The original tank held 1,084 eighths, of which 284 came from the spring. After upgrading to alpha.50 on `0632bb9` it held 1,128, including 328 from the spring. Restoring the original backup in the older client gave 1,132 with 332 supplied. The closed side held 378 on all three readings.

The [test](../../../tools/flow_recovery.py) adopted and released the stream, restarted, disabled and re-enabled Flow, confirmed fresh spring supply and reopened a disabled copy in stock Horizon. The stream had 50 wet cells before adoption, after disabling and on stock. The fountain stayed unchanged. Stock opened the disabled world without offering a backup. Keep the entire old world with its matching mod and game before upgrading. This is a single-player recovery test.

## Joining a server without Flow

| [Guest · Realistic](guest-realistic.png) | [Same guest · Off](guest-off.png) |
| --- | --- |
| ![The client draws pale translucent water against a bedrock gate](guest-realistic.png) | ![The same gate with Horizon blue water](guest-off.png) |

The launcher built **Flow Visuals** in its own instance from the [client-only archive](visuals.json). A second, unmodified Horizon client hosted the [loopback session](guest.json). The guest cycled through Smooth, Realistic, Voxel, Off and Smooth while both sides retained exactly the same water blocks. After the stock host opened a gap, the two clients agreed on 128 wet cells, 25 downstream.

Only the appearance changes on that connection. The guest does not control a Flow solver on the host. The three enhanced styles look very similar in this small stationary tank.

## A moving boat after a fresh capsize

| [Afloat](resurfaced.png) | [Rising after capsize](wave-inverted.png) | [Missed click](missed-boat.png) |
| --- | --- | --- |
| ![Chest boat floating in the pool](resurfaced.png) | ![Boat rising keel up near a player on the bottom](wave-inverted.png) | ![The hull remained inverted on the surface](missed-boat.png) |

The [fresh dedicated run](boat-wave.json) **failed the empty-hand recovery step**. Draft measured 189 mm at first, 233 mm with four stacks of iron blocks and 281 mm with the player aboard. Floodwater also increased between readings. The slower pulse added 212,992 units over four six-step intervals with capsize disabled. The server saved 3,072 units in the boat. The same amount survived restart. Bailing preserved all 13,586,056 units. The hull then rose from Y 60.01 to Y 62.70 without a rider.

After enabling capsize, the second pulse added the same 212,992 units in four consecutive steps. The passenger was ejected, both clients saw 180° roll and the game refused boarding. The boat was still rising at 0.131 blocks per tick when the test aimed. Between the Y 61.89 reading and the click, the keel passed above the crosshair. No arm swing was recorded. The hull remained inverted. This differs from the [earlier successful click](#recovering-the-stranded-boat) on an already settled boat. The two waves also used different effect switches, so the result cannot isolate the impact of pulse spacing.

## Two clicks after restarting the boat test

| [After restart](reopened-inverted.png) | [First click](upright-fresh.png) | [Second click](seated.png) |
| --- | --- | --- |
| ![The keel points up after the dedicated world reloads](reopened-inverted.png) | ![The chest faces up after the first click](upright-fresh.png) | ![The player is aboard but the sides disappear into the water](seated.png) |

The [two players](reboard.json) rejoined a copy of the stopped [fresh capsize run](boat-wave.json). Both saw 180° roll, with boarding disabled. The first attempt to set up this replay stopped before either click because the pilot faced away from the hull. The [test](../../../tools/flow_boats.py) now turns both players toward the boat, waits for it to surface and aims at its latest position. It uses commands to position the players and ordinary empty-hand use for both clicks.

The arm swung once from 1.63 blocks away. The pilot saw 88° partway through the turn and the server reported 4° after it settled. The next swing from 1.64 blocks boarded one passenger. The chest retained 50% cargo and no water. Both the live reading and the [stopped save](reboard-save.json) held 13,799,048 water units.

**Recovery passed. The seated waterline failed visual inspection.** The passenger stayed seated. The boat's base was at Y 62.523, with a requested draft of 255 mm. A subsequent gauge sample in its column returned Y 63.245. The readings came from different ticks and the surface includes displaced water. The side of the hull is visibly submerged. This also happens with ordinary boarding, without using `/ride`.

To repeat only the restart, pass `--boats --resume-capsize PREVIOUS_OUTPUT` to [flow_loopback.py](../../../tools/flow_loopback.py) with a new output directory, matching dedicated server and client, and the same test configuration. The previous local run must have saved the inverted boat. The tool checks its build identities and water balance and runs on a copy. The private test server files are excluded from the release.

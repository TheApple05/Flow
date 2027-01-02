# Try Flow on a disposable world

**[Flow 0.2.0-alpha.60 · Cascade Cove](https://github.com/TheApple05/Flow/releases/tag/v0.2.0-alpha.60)** · [Get the mod](https://github.com/TheApple05/Flow/releases/download/v0.2.0-alpha.60/Flow.hmod) · [Explore the Cove](FLOW-SHOWCASE.md) · [Test results](flow-proof/cove/alpha60/README.md) · [Compare waves and boats](flow-proof/cove/alpha60/README.md#back-to-the-original-cameras)

Use the official Windows x86-64 launcher with Horizon 26.4.1. The package contains the Flow mod. The launcher compiles its native code against the stock game. You can play without a checkout of Horizon, the experimental fork, the example mods or a shader pack.

For an older download, use its own instructions. [0.2.0-alpha.1](https://github.com/TheApple05/Flow/blob/v0.2.0-alpha.1/FLOW-GUIDE.md) used a different nightly. Install matching gameplay builds on every participating client and server.

Flow changes water in the Overworld. In an ordinary world you choose where physics starts. The optional Cascade Cove world starts with working water, two gates and a field guide. No showcase download is required for ordinary play.

**Use a copy of your world.** Stop the game or server and back up the entire save first. A flood can outlast the mod. Normal Horizon water can refill a leak from outside a selection. Keep a separate copy from before each upgrade.

**Allow extra frame time.** On one Windows PC, an [earlier comparison](flow-proof/cove/timings/README.md) found losses of 75.74% in clear weather and 71.33% in rain at the waterfall with alpha.1. The [alpha.26 study](flow-proof/cove/timings/river/README.md) measured 67.46% and 58.93%. These percentages belong to their respective builds. Test your own hardware. Use `/flowstyle off` to return to the standard surface. That only changes presentation.

## Install

**Use the native package for gameplay.** Verify `Flow.hmod` against [SHA256SUMS.txt](https://github.com/TheApple05/Flow/releases/download/v0.2.0-alpha.60/SHA256SUMS.txt). The scripts below assume Windows PowerShell, Python 3 and the official launcher on PATH. Native code runs with your account permissions. Read the mod source before choosing to trust it.

Choose **one** package per instance. [Flow.hmod](https://github.com/TheApple05/Flow/releases/download/v0.2.0-alpha.60/Flow.hmod) contains the full simulation. [Flow-Visuals.zip](https://github.com/TheApple05/Flow/releases/download/v0.2.0-alpha.60/Flow-Visuals.zip) supplies client-only effects for ordinary servers. All packages share the same mod ID.

### Native gameplay

1. Use a fresh Horizon 26.4.1 instance with [Windows nightly `0632bb9`](https://github.com/horizon-rust/horizon/tree/0632bb989214233e82dcd837950a521c15d97d02). The mod manifest pins [SDK `66610a2`](https://github.com/horizon-rust/horizon/releases/tag/sdk-66610a21ef0f07dd79a9c333f58d96a10c3b4186) for source builds. Tests used launcher 0.2.178. Sign in to Horizon with an account that owns Minecraft Java Edition for normal play. If you already have `nightly-2027-01-01-0632bb9` installed and prepared, skip the first two commands below. `prepare` needs the actual Minecraft 26.4.1 game files. If it only finds a version manifest, play 26.4.1 once with your Minecraft launcher or choose its game folder in Horizon. You can also sign in and prepare the resources through Horizon.
2. In the download directory, run `Get-FileHash .\Flow.hmod -Algorithm SHA256` and compare the complete value with the line for `Flow.hmod` in the checksum file. The SHA-256 for this build is `2138732cf4f47c4ef4ef7747981db3960c276680aa1310d4034112d0bd23e3bc`. Native Flow needs the launcher build step below.
3. Start with an empty `FlowPackage` directory and a new instance name. Run the following [launcher commands](https://github.com/horizon-rust/horizon/blob/0632bb989214233e82dcd837950a521c15d97d02/docs/modding/src/how-to/native-mods.md) and use **Play** on **PublicFlow**, or run `horizon-launcher play --instance PublicFlow`. In a new world with commands enabled, check `/flowstyle status` and `/flow status`. The [optional world](FLOW-SHOWCASE.md) puts you on a deck where you can see the water arrive.

```powershell
horizon-launcher install nightly-2027-01-01-0632bb9 --download-only
horizon-launcher prepare --version nightly-2027-01-01-0632bb9
python -m zipfile -e Flow.hmod FlowPackage
horizon-launcher instance create PublicFlow
horizon-launcher instance version PublicFlow nightly-2027-01-01-0632bb9
horizon-launcher native-build FlowPackage --instance PublicFlow --version nightly-2027-01-01-0632bb9 --trust-native-code
```

4. For a server, use the launcher native server export. After review, run `horizon-launcher native-build PATH_TO_EXTRACTED_MOD --server-output EMPTY_DIRECTORY --version nightly-2027-01-01-0632bb9 --trust-native-code`. Point `engine.path` in the server’s `server.toml` at the exported `horizon-engine.exe`. Follow normal server setup including the EULA. Use the same gameplay version on the server and clients. See the [two-player checks](flow-proof/cove/alpha60/README.md#village-dam-and-laboratory) and [earlier village test](flow-proof/dedicated.md).

If Horizon reports that the resources aren't registered (`exit 78`), run `horizon-launcher prepare --version nightly-2027-01-01-0632bb9` in the same launcher installation, then use **Play**. A copied `.local` directory can have identical game files and still lack the launcher's registration. Importing the package from GitHub also requires its own native-code approval before the launcher will build it.

### Check the full release against Git

For an independent check, download the uploaded release assets into one empty folder. Omit GitHub's automatically generated source archives. Use a trusted Flow checkout with the release tag available and Python 3.11 or newer. Run `python tools/flow_verify.py v0.2.0-alpha.60 PATH_TO_DOWNLOADS`. The check compares every packaged source file, guide and showcase with the tag, rebuilds the expected client-only file list and checks all published hashes. It reads the downloads without running the mod. Reviewing code and testing gameplay are separate steps.

## Servers without Flow

Use the matching `Flow-Visuals.zip` in a separate client instance for these servers. This is the client-only native package with a ZIP extension. It contains local shaders and style commands, with no solver or server commands. Keep it separate from gameplay packages. A stock Horizon server can reject the full gameplay package even with water simulation off. Other servers may have their own mod policies.

Install and prepare the same stock Horizon nightly as above first. After verifying and reviewing the visuals package, use a new instance.

```powershell
python -m zipfile -e Flow-Visuals.zip VisualPackage
horizon-launcher instance create FlowVisuals
horizon-launcher instance version FlowVisuals nightly-2027-01-01-0632bb9
horizon-launcher native-build VisualPackage --instance FlowVisuals --version nightly-2027-01-01-0632bb9 --trust-native-code
```

## Open the gate

Use a fresh creative Overworld with commands allowed. **These commands overwrite blocks** near (0, 180, 0). Run one line at a time.

```text
/gamemode spectator
/tp @s 0.5 188 12.5 180 25
/fill -6 179 -3 6 187 3 barrier
/fill -6 179 -3 6 179 3 bedrock
/fill -5 180 -2 5 187 2 air
/fill 0 180 -2 0 184 2 bedrock
/fill 0 185 -2 0 187 2 barrier
/flow region -5 180 -2 5 187 2
/fill -5 180 -2 -1 183 2 water
/flow status
```

Expect 800 units in the closed tank. Each full water block holds eight units. Open with `/fill 0 180 -1 0 180 1 air`. Allow about 30–45 seconds to settle. Close with `/fill 0 180 -1 0 180 1 bedrock`. Verify 800 again. Run `/flow spring -4 186 0` and check that the total rises by the reported supply. Remove the spring with `/flow remove -4 186 0`.

## Before converting an existing stream

Operators with permission level 2 control water. Use a loaded area and include the bed, banks, inlet and outlet. A preview can cover up to 4,096 cells including solids. Give each position as three integers.

1. Run `/flow preview <min> <max>` and `/flow inspect 1`. Inspect the other numbered bodies. Check whether the proposed feed matches the source of your stream. A short view of a river cannot establish its entire catchment.
   - Compare `/flow proposal 1` and `/flow route 1`. Repeat with the other proposal numbers. Stand near the site in the Overworld. The operator who made the preview sees a gold spring and a white pulse travelling along the teal branch. Orange marks cells another proposed source can also reach. Lines can show through rock so you can follow a cave stream.
   - This is a 20-second sketch of connected, level or downhill water in the preview. The pulse shows connectivity. It cannot measure velocity, prove the spring is permanent or reveal a source outside the box. `/flowpath` reports drawing status. Use `/flowpath hide` to clear locally or `/flow route 0` on the server. Preview again after any edit.
2. If the site is a fountain, a farm or uncertain, run `/flow keep`. This leaves the site under Horizon's rules and excludes it from Flow selections. Review it with `/flow kept 1`. To relinquish a protection, use `/flow release <pos>` inside it. Up to 32 separate sites can be protected.
3. For a reviewed, low-risk site, the same operator can run `/flow adopt balanced`. A changed site needs a new preview. Flow refuses automatic adoption when a source or build is uncertain. **Adopting Custom bypasses that precaution** and starts finite water without automatic feeds.
   - When there are several feeds, compare each proposal and trace before using `/flow adoptfeeds balanced` to take all of them together. Other warnings still block this step. Keep the site under Horizon if any branch is unexplained.
4. Verify `/flow feed 1` and `/flow status`. Use `/flow rate <pos> <rate>` to set a spring to 1–8 eighths per four ticks, or `/flow remove <pos>` to cut off a supply. A regional `/flow ocean <pos>` can both supply and take back water. `/flow seep <pos>` draws on finite groundwater. The direct `/flow region <min> <max>` command in the gate exercise replaces the selection and clears local feeds. Reserve it for known fixtures.
5. On builds with [seasonal springs](flow-proof/cove/supplies.md#seasonal-springs), try `/flow recharge <pos> 2`. It protects a dry supply of up to two eighths every four ticks. Enable `/flow effect groundwater true` to supplement it from the aquifer. Rain and snowmelt over exposed soil replenish the aquifer when those effects are on. Use `/flow rate <pos> 2` to switch back to a fixed supply before downgrading, and keep a pre-conversion backup.

### Measure an infinite source

Protect a filled two-by-two well and note `/flow kept 1` before and after removing one source with a bucket. The counters start when you protect the site. `other_out` records the withdrawal. When Horizon fills the gap from the neighbors, `flow_in` records the gain and `formed` counts new sources. `refill` is the part of that gain occurring in the transition to a source. A flowing cell that already holds seven eighths adds just one more. `net` includes every gain and loss since protection. Compare it with the change in the well's contents.

The meter counts free-standing water in eighths of a block. It excludes waterlogged solids and cannot distinguish a stream entering the volume from one spreading within it. `/flow rules` retains totals across releases of protected areas. Per-site readings end when the area is released. Keep a backup before upgrading. An older version cannot read metered protection records.

Use `/flow rules` to inspect the current policy. For an ordinary basin, run `/flow mode realistic`, read the effects and then `/flow apply realistic` to confirm. Substitute the same mode in both commands. The showcase has its own controls.

On seasonal builds use `/flow weather` for [soil, runoff and heat controls](flow-proof/cove/supplies.md#rainfall-infiltration-and-heat). Try `/flow effect flooding true` and `/flow effect drought true` independently in a disposable basin. To stop either, repeat the command with `false`. Water already released stays in the world.

| Mode | What changes |
| --- | --- |
| Visual | Normal water and movement with local graphics |
| Enhanced | Normal water and movement with server wakes |
| Balanced | Finite basin, currents, flotation, boat response, surge and reviewed feeds |
| Realistic | Also precipitation, snow, groundwater, evaporation, freezing and undertow |
| Simulation | Adds capsize, extra air consumption and underwater blast hazards |
| Custom | Adjust individual rules with `/flow effect <name> true` or `false` |

Use lowercase names. Regional switches include `currents`, `boats`, `float`, `sink`, `undertow`, `rocking`, `capsize`, `drowning`, `pressure`, `surge`, `rain`, `snowmelt`, `groundwater`, `evaporation` and `freeze`. Ice remains a real block. Capsize can eject passengers. Full hull roll is still experimental work.

## Follow water at the shore

In a separate, loaded test area with no active basin or automatic simulation, use `/flow shore <x> <sea-level-y> <z>` at the northwest corner. This manages **32 × 40 columns** extending east and south. Choose a shallow, open site. Each column has one continuous body over a bed. The vertical survey runs from eight blocks below the reference up to ten above it. A new shore is closed. Enabling `/flow tide true` opens a sea boundary and changes the water budget. Keep it off for a sealed experiment.

You can also try automatic placement outside this shore. Establish the shore first, then run `/flow auto true`. Try a separate channel, check `/flow owner <pos>` on both sides and compare the two inventories before and after restart. The solvers cannot exchange water through the shared wall. A regional selection still needs a separate test. [The adjacent flume](tools/flow_neighbours.py) gives the exact layout.

Read `/flow surf` for the balance, `/flow phases` for film, soil, groundwater, snow, slush, ice, vapor and hanging drops, and `/flow composition <pos>` for a water sample. Shore measurements use **4,096 units per block**. Regional measurements use **eight**. See [Cascade Cove](FLOW-SHOWCASE.md) for currents, brushes, weather, wave events, waterfall controls and the nine-site route.

For an elevated pool use `/flow shelf <min> <max>` with both opposite corners in increasing coordinate order. In Cascade Cove, `/flow shelf -4 126 -9 4 126 -3` measures the inside of the test tray. It counts only water resting on supports in the inclusive box. The `perched` reading from `/flow surf` covers the entire cliff.

### Swim through a meadow

In a managed shore, look for rooted seagrass or kelp. Read `plants` and `surveyed` with `/flow surf`. On a copy of an older world wait for 1,280 surveyed columns. Splash beside a group of cod with `/flow splash <x> <y> <z>` and watch `fish_wakes` and `turns`. The shore's `currents` switch controls the added turn impulse. The `trails` switch controls tail wakes. Fish still displace water when both are off. See the [pool experiment and save changes](flow-proof/cove/habitat.md). Back up the world before upgrading.

### Watch a leaf turn in the current

Try a shallow managed pool or an ordinary stream with cherry or oak leaves over the water. Set Smooth and High, then use `/flowstyle drift 100`. Look beneath the canopy. Watch for petals and twigs, then disturb the water. A snagged leaf can float free when the current turns. Water striders favor shallow, calm patches in warm or temperate wet habitats. A deep bare pool can stay empty.

The **Drifting leaves and insects** slider in Horizon settings accepts 0–100 and starts at 75. The same value travels in an exported local preset. Set zero to clear these details. Use `/flowstyle status` to check the number of drifting pieces, how many are caught and how many contact rings remain. These count active pieces in the simulation area, including any outside the view. At 100, Balanced allows 12 pieces, High 26 and Cinematic 48. Low and Potato skip this canopy pass. Auto follows its current budget.

Flow samples the canopy above the managed shore and ordinary water. A higher solid roof can hide leaves from this survey. The tracers are local and temporary. They follow the measured water, including its response to wind. They cannot clog a gate, move a boat or add water to a pool. The separate Visuals package supports this effect over ordinary water. [The canopy trial](tools/flow_drift.py) compares the bare pool, a canopy, a splash and lower settings on an expendable world. The `--ordinary` option uses stock water and walks the camera across the sampling area.

### Watch the same pool at dawn and midnight

Start on a disposable copy of a managed shore. Use matching gameplay versions on the server and clients. Choose High with optics, mist and algae enabled. Face the water at a shallow angle.

1. Set `/time set 50`. Look for a low, broken layer of mist over quiet open water. Compare with `/time set noon`. Wind, strong currents, ice cover and shelter limit it.
2. At night, try a coastal pool. Disturb a patch of warm, clear, nutrient-rich salt water with `/flow splash <x> <y> <z>`. A brief blue-green glow should follow the moving water and fade. A uniform stream alone cannot trigger it. Turn off the effect with `/flowstyle effect algae false`.
3. For a controlled comparison, an operator can set `/flow brush <x> <y> <z> 8 seawater 100`, `/flow brush <x> <y> <z> 8 algae 23` and `/flow brush <x> <y> <z> 8 celsius 20` in a test pond. The seawater percentage changes the mixture from fresh at 0 to ocean water at 100. It does not change the volume or set the temperature. These edits persist and can affect freezing. Replacing the mixture with fresh water is a new edit. Use your backup to restore the original mixture.
4. Set the temperature brush to 95 °C. Look for rising wisps above the hot water. Use `/flowstyle effect mist false` to remove mist and wisps. This change leaves the server's stored water untouched.

`/flowstyle status` reports submitted fog and steam patches and the number of luminous columns above a small intensity threshold. These counts include effects outside the camera view. The atmospheric layer uses four-block patches, with temperature sampled over eight blocks. It estimates the air temperature from the time, weather, terrain and shelter. Bioluminescence describes a response in the water material. It does not illuminate nearby blocks. The [controlled trial](tools/flow_twilight.py) captures all eleven views. Visuals on a stock server has no access to this physical water data.

### Load a boat and recover the water

Use the same release on both clients and the server. In a detailed shore, float a chest boat, add cargo, then board. Run `/flow hull <x> <y> <z>` close to the boat to read passenger count, cargo percentage, draft in millimeters, pitch and roll in degrees and water carried aboard. The search radius is four blocks. On a second client, use `/flowboats` to check which hulls actually loaded.

Watch `wet` for the number of supported corners and `beam_mm` for the difference in surface height across the boat. `heel_permille` combines the tilt of the supporting water, roll speed and ballast. A value above 1000 can trigger a capsize when all four corners are wet and the switch is on. `age` counts steps since the last observation. A sample from the previous solver step usually reads 1. These readings reset on reload. The actual roll and water aboard survive the save.

- Rocking starts enabled. Turn it off with `/flow shoreeffect rocking false`.
- Test `/flow shoreeffect flooding true` in a closed test pool. A breaking wave can move some of the pool into the boat. Save and reopen the world, compare `water`, then set flooding to `false` and let the hull drain. Check `/flow surf` before removing the shore.
- Sinking and capsize are separate opt-ins. Use `/flow shoreeffect sinking true` and `/flow shoreeffect capsize true` only on a test copy. A passenger can be thrown out. Try using an empty hand on an inverted hull. Turning capsize off also requests recovery. Aim at the current position of the moving boat. The [two-player recovery test](flow-proof/cove/alpha60/README.md#flood-restart-and-recover) needed separate clicks to right the boat and climb aboard. A passing wave can move it out of reach.

### Watch the waterline

Float at eye level facing a dry bank and cross the surface slowly. In the [waterline build](https://github.com/TheApple05/Flow/commit/897a6f13fd57155c7cc79071895d773e4cd5dab7), look for the lower part of the view to pick up the water tint first. `/flowstyle effect underwater false` disables Flow's waterline and underwater fog treatment. The host still chooses a single fog state for the camera.

**Camera drops** starts off. Enable it with `/flowstyle effect droplets true`, dive for a moment and rise into the air. The drops should appear at the edge of your view and drain away in under three seconds. Turn them off independently with `/flowstyle effect droplets false`. Compare the [camera trial](tools/flow_lens.py) on a copy. It changes blocks and the time of day.

### Walk out onto a dry bank

Wade into shallow water, swim into the current, then step out and keep walking. The server counts strides and swimming strokes separately. Each wet body carries up to 24 of the shore's 4,096 units per block. A drop from a sleeve or water deposited by a foot spends one of those units.

| Owner command | Default | What to watch |
| --- | --- | --- |
| `/flow shoreeffect trails true` | On | Strides, swimming pulses, retained film and water shed on dry ground |
| `/flow shoreeffect drag true` | On | Resistance to movement relative to the local current |
| `/flow shoreeffect gear true` | Off | Heavier equipment increases displacement, retained water and downward force |

Substitute `false` to disable one effect. Use `/flow surf` to read `coating`, `strides`, `strokes`, `drips` and `prints`. The first is the amount still on bodies. The others count events since the patch loaded. A teleported or departing swimmer releases the remaining water at the previous contact. Saving queues it there for the next load. Temporary motion history stays out of the save.

If a mob stays in the pool while you prepare to release the shore, turn trails off and wait for the retained water to clear. A block can show the latest heel and toe print for up to 128 water ticks. A flood, new bed or frost erases it. The print is cosmetic and the transfer of water persists. The player's clothing texture is unchanged.

## Set your own view and sound

Open **Options → Mods → Flow → Config**. Choose a style there or open the field guide beside playing water. Auto targets 60 FPS initially and respects Horizon's own limit. The target is a budget for adjusting local detail. It never caps the game or changes simulation speed. The radius slider sets the nearby detail range in blocks. Leave it at zero to follow your quality preset. The sound sliders adjust six separate sources. Hover over the frame chart on the Developer page to read one interval.

The Developer page also shows the active detail level. Auto evaluates separate windows of at least one second and six frames. The chart keeps every spike. Only the adaptive decision sets aside the longest interval in each window. Three consecutive windows averaging more than 125% of budget step down to Low, then Potato. Six windows below 106% of budget restore one level. Select a preset manually to keep its detail fixed. Horizon reports the whole frame interval here, including waits. Flow cannot tell how much of that was CPU work, GPU work or memory pressure from this counter alone.

### Read the live graphs

Open **Developer** at Cascade Cove or **Statistics** from the ordinary water settings panel. **Next graph** switches between the last 128 frame times, wet cells, airborne parcels, shore payloads, arrival gaps and shore array sizes. Each chart scales to its own peak. Point to a bar to read a value. Orange frame bars exceeded 33.33 ms.

**Hold graphs** keeps a copy of all six histories. You can change charts while watching a wave or opening a gate from a second client. Water, frame sampling and Auto continue to run. **Resume graphs** returns to live data. Leaving the page releases the copy.

The last five charts sample incoming shore updates. A distant view can contain fewer cells and arrive less often. Payload counts the shore message before transport overhead. Arrival gap uses the client render clock, so two deliveries in one frame can read zero. Array size counts the current decoded cell, parcel and ice elements. It excludes previous frames, ledge maps, unused capacity and graphics memory. Flow Visuals only shows local frame times.

### Edit a shared shore

Open `/flowmenu` in the Cove. Choose **Developer → Server → Physics**. In an ordinary world, start at **Statistics**. The full mod needs an active Flow shore, the Overworld and operator level 2. Opening the panel reads the server's values. The simulator continues running.

1. Choose **Next control** for gravity. The white mark follows the last server reading. Click **+10**. The amber bar and proposed number are local until you press **Apply**. Use **−1** or **+1** for fine adjustments.
2. Apply to save that one field on the shared shore. Everyone experiences the change. To discard an edit, use **Reload** or **Back**. A reply saying the shore changed means Flow refreshed the panel and left the other edit intact. If the server does not answer, check `/flow physics` before trying again.
3. To restore a setting, adjust it back to its previous value and apply. This will not reverse water that has already moved. Use a copy of the save for experiments.

Cycle through feed units per step, gravity, viscosity, surface tension, X and Z wind, tide, wave limit, weather response, impact, event frequency and event strength. Positive X is east and positive Z is south. A wind setting of 10 contributes one block per second. Event frequency starts at zero. Raising it allows spontaneous events. Appearance presets cannot change these controls.

### Record server timing

An operator in the Overworld can open **Developer → Server → Start sample**. From an ordinary world, start at **Statistics**. Read the rolling average supplied by Horizon. Choose **Flow work** to see the average time Flow spent updating the showcase, water and wakes over each five-tick interval on a native server. This excludes time waiting for the simulation lock, other hooks and the recording itself. The two graphs use different windows. Portable servers expose the host average only.

Use **Stop sample** to end the recording early. Closing the panel or holding a chart leaves the recording running for up to 600 simulation ticks, about 30 seconds at 20 Hz. Each of up to eight operators receives their own 18-byte updates. Disconnecting, changing dimension or losing access ends delivery. A stalled graph can still show the last sample.

The equivalent commands are `/flow graph true` and `/flow graph false`. Check your own last received values with `/flowstyle graph`. A recording is temporary and never goes into the save. No recording starts when opening the menu.

To share appearance and sound, use **Water settings → Details → Sound → Export preset** or `/flowstyle export`. This writes `config/flow/appearance.cfg` in your game folder, replacing any previous export. Copy it to the same location in another instance, then choose **Import preset** or run `/flowstyle import`. Keep your current preset elsewhere if you want to return to it. Import starts from defaults and accepts up to 2,048 bytes of local preferences. Unknown settings, repeated keys and invalid values leave the current appearance unchanged. Server rules, operator permissions and world data stay local to their world.

Open `/flowmenu` and choose **Water settings**. Each client can use `/flowstyle smooth`, `realistic`, `voxel` or `off`. Use `/flowstyle quality` followed by `auto`, `potato`, `low`, `balanced`, `high` or `cinematic`. Check the shader and active options with `/flowstyle status`. Use `/flowstyle reset` to restore defaults. Switching graphics off leaves server water running.

Use `/flowstyle terrain` to check the Overworld renderer. `columns` counts loaded columns with known palettes. `dry` counts section rebuilds skipped because none of the six water or plant types could be present. `candidates` counts possible matches and `unknown` counts rebuilds with incomplete information. Both get a full scan. `reopened` counts previously dry sections marked for scanning after placing water or a water plant. Counters reset when leaving the level.

The counters `inland` and `simple` count nearby surface quads using enhanced or basic lighting. `falling` counts the moving faces on exposed, falling Horizon water, including underground. Try `/flowstyle effect optics false` and watch the count drop to zero. Use `/flowstyle effect optics true` to restore it. `beads` counts camera drops being drawn, `exits` counts detected surfacing events while the effect is enabled, and `line` counts patches covering the waterline. These numbers describe rendering and can change without any water entering or leaving the world.

- `/flowstyle effect <name> true` or `false` controls `biome`, `depth`, `transparency`, `refraction`, `underwater`, `caustics`, `sediment`, `mud`, `algae`, `storms`, `foam`, `ripples`, `spray`, `bubbles`, `mist`, `wetness` or `droplets`.
- `/flowstyle volume <name> <percent>` sets `fall`, `surf`, `creek`, `spray`, `bubbles` or `rainfall` from 0 to 100.
- For a clear view of the moving geometry, open **Water settings → Details → More details → Optics** or run `/flowstyle effect optics false`. A fixed light shows the shape of the water, including breaking fronts, sheets and detached drops. Set it to `true` to restore the saved effects. This is a local diagnostic. The server keeps running.

### Ice in a selected region

`/flow effect freeze true` enables both ice growth and thaw in the selected region. Only full, settled, exposed water can freeze along a bank. Protected spring cells stay open. In warmer weather an exposed cube can melt, and strong block light can thaw covered ice. Flow changes at most one block per second while the region is loaded. Use `/flow effect freeze false` to suspend both changes.

- In `/flow status`, `ice` counts the eighths currently held in ice that Flow created. `frozen` and `thawed` count conversions during this session. Include `ice` when checking current storage. Adding the cumulative counters would double count water.
- A successful melt returns eight units at that position. Ice present before adoption and blocks replaced by a player stay under Horizon rules. Other game mechanics can still melt them.
- Saves with tracked ice use the newer regional format. Older saves contain no ice ownership. For a downgrade, restore the whole closed backup made with the earlier mod. The [test](tools/flow_thaw.py) freezes a pool and changes a cube by hand before the restart.

## Automatic physics and recovery

For an update, record the instance name, Horizon build, package and world location. Stop both clients and the server. Keep the old package, its runtime and a complete, closed save together. Install the new release into a fresh instance. Try only a copy of the save. Revisit a known spring and a closed gate, compare `/flow status` and `/flow surf`, then stop and reopen. If a source disappears, water stops moving or a balance fails, keep that copy for diagnosis. Go back to the old instance with the original backup.

- Before removing a managed shore, turn off the feed with `/flow dryfall`, turn down waves with `/flow waves 0`, let airborne water land and give held water space to return. Check `/flow surf` before `/flow unshore`. Release returns water to block precision. Sub-block information can be lost.
- **Use automatic physics on a disposable copy only.** `/flow auto true` tracks newly placed plain water from a player or a command, water released from displacement and water arriving through a verified inlet. An older stream keeps its original Horizon ticks. `/flow wake <pos>` wakes nearby managed water without converting a stream. Use `/flow owner <pos>` to see which rules own a position. For a reviewed conversion of an existing feature use the preview steps above.
- Automatic physics can hold 8,192 finite positions. Monitor `managed`, `pending` and `skipped` in `/flow status`. At capacity, a new placement can stay under normal rules and a split can wait. A restart rechecks saved positions against actual block amounts. Shut down with a normal save. Upgrading an older save with no ownership record leaves old water to Horizon. Use `/flow auto false` to release automatic management. Re-enabling it will leave the released water under Horizon rules.
- The automatic displacement reserve keeps up to 4,096 pending edits while there is no room nearby. A save stores held volume. Watch `reserve` for held eighths and `skipped` for a full work queue. If either persists, check the surrounding blocks, make room and wake the location. Do not remove the mod until the reserve is empty. In the [dedicated server test](flow-proof/cove/alpha50/README.md#restoring-held-water-and-removing-flow), opening a space across the chunk boundary and running `/flow wake 15 179 0` at the blocked cell returned one full block. Use your own blocked cell’s coordinates and confirm `reserve=0` with `/flow status`.
- In automatic mode an operator can give an ocean inlet permission to supply water with `/flow coast <pos> true`. Use an existing deep, open, natural surface at sea level, outside the selected region. This checks the generated terrain and present water. It does not prove that a bay still connects to the sea. Sealing a gate cuts off the canal. Revoke the inlet with `/flow coast <pos> false` before altering the coast. This permission is saved by coordinate. Check `coast_in` and `coast_out` separately from regional counters.
- Use `/flow disable` to hand active water back to Horizon. `/flow enable` restarts management. Sources can persist. Turn off the local style separately. A master switch cannot undo a flood, restore a consumed bucket or reverse normal water updates.
- Check for stored displacement in every active basin. Open a return route and revisit the site before removing the mod. Never delete individual files in `horizon-mod-data` to clear a warning.
- To remove Flow, disable it, save and exit. Return to an ordinary stock client and matching server without the mod. Open a **copy** first. During the [upgrade from alpha.50 to alpha.60](flow-proof/cove/alpha60/README.md#upgrading-from-the-public-alpha50), Horizon backed up all 27 save files. **Stock Horizon opened the disabled world without a warning or a new backup after removal.** Restore the whole pre-upgrade backup to undo changes or downgrade safely. Newer settings and water records can be unreadable to older versions.

Simple air and water are the reliable test case. Selected partial blocks have flow paths. Keep complex waterlogged builds protected until you have tested them on a disposable copy. The preview cannot identify every supply. See [remaining work](FLOW-ROADMAP.md).

## Rebuild

Use the [official CLI](https://github.com/horizon-rust/horizon/blob/main/docs/modding/src/tutorials/01-setup.md) in the `flow` directory and run `cargo horizon-mod build`, then `cargo horizon-mod check target/horizon-mod/flow.hmod`. The manifest pins the SDK. No engine checkout is required. To build the client-only project instead, run `python tools/flow_visuals.py FlowVisuals` from the archive root, then build inside the new directory.

Keep the gameplay project's `Cargo.lock` alongside its manifest. The SDK generated it during the public interface layout check. The release verifier compares this exact file with Git. The client-only project has no public server interfaces and does not carry that lockfile.

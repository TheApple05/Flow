# Cascade Cove

[Flow](Flow.md) · [Install the mod](FLOW-GUIDE.md) · [What we verified](flow-proof/cove/alpha60/README.md) · [Roadmap](FLOW-ROADMAP.md)

Follow the river over a 112-block fall. You can swim behind the water, change its path or travel to the reservoir and open the gates above the village. The showcase is optional. Keep it separate from worlds you care about.

## Open the world

1. Install [Flow 0.2.0-alpha.60](https://github.com/TheApple05/Flow/releases/tag/v0.2.0-alpha.60) in its own instance. Use the full gameplay package on matching clients and servers. Flow Visuals alone cannot run the showcase.
2. With the game stopped, extract [CascadeCove.zip](https://github.com/TheApple05/Flow/releases/download/v0.2.0-alpha.60/CascadeCove.zip) into the instance's `saves` folder. Check that the path ends in `saves/CascadeCove/level.dat`. Keep the `horizon-mod-data` folder inside that same save. Give an existing copy a different name first.
3. Load Cascade Cove in singleplayer. In multiplayer the server needs the world and every participant needs the matching gameplay mod. Use operator permissions for the experiment controls.
4. Open chat and enter `/flowmenu`. Choose **Explore** to start on the deck. The first water takes several seconds to fall from the lip. Use **Travel** to look around in Spectator. Return with **Back to deck**. To see how each style treats the same water, use **Options → Mods → Flow → Config** or cycle through `/flowstyle realistic`, `/flowstyle voxel` and `/flowstyle smooth` without moving.

For the first view, follow the rocks from the deck toward the sea. Hold still at the waterline and compare the dark troughs with the silver ripples. Dive and look back toward the cliff. [See the same wave from four heights](flow-proof/cove/alpha60/README.md#one-wave-from-four-heights).

To generate a fresh archive from this source checkout, use Python 3.11 or later with NumPy and nbtlib installed. Run `python tools/flow_showcase.py --package CascadeCove.zip` from the project root. Use a new filename. This builds the showcase from ordinary blocks without copying any player save. The [world receipt](flow-proof/cove/world.json) identifies the exact archive used in testing.

## Three things to try

**Redirect the falls.** From the deck, fly up to the falling water and add stone across part of its path. Look for the first impact moving up to the new shelf. Remove the stone and watch the pool below. Open **Developer → Water balance** to see the amounts entering and leaving. The impact coordinates in `/flow surf` are measured in centimetres from the corner of the active shore at (−16, 63, −12).

**Carry some water.** Stand at the pool with a single empty bucket in your main hand. Look down at the water. Crouch and use the bucket to take up to one sixteenth of a block. Check the quantity on the bucket, stand up and use it on the pool to pour the measure back. This interaction belongs to the active shore.

**Flood the village.** Visit **The Dam**, then choose **Experiment → Open dam**. Watch the reservoir drop. Close the gate and inspect the village. The water stays downstream. The Hydraulics Lab has a separate tank controlled by **Open tank** and **Close tank**. Extract a fresh copy to restore the initial levels.

## The field guide

| Page | What to do |
| --- | --- |
| Explore | Swim, build or walk from the deck in Creative. |
| Cinematic | Follow the camera from the lake to the sea. Use **Stop tour** for an early return. |
| Experiment | Change the gates, surf and falling supply. **Weather & light** changes the shared sky. |
| Benchmark | Follow the shorter fixed route. Record performance separately with the [comparison tools](flow-proof/cove/README.md). |
| Developer | Inspect the shore and the selected region. Shore units are 1/4,096 of a block. Gate readings are eighths. |
| Travel | Visit Cascade Cove, Whispering Creek, Mirror Lake, The Abyss, Stormbreaker, Crystal Caverns, The Dam, Hydraulics Lab or Tropical Lagoon. |
| Water settings | Choose Smooth, Realistic, Voxel or stock water. Set local quality, tune details or adjust sound. |

The nine views share one world. The continuous surf model currently covers the central pool. The dedicated dam and lab simulate bounded volumes. Reaching a viewpoint does not establish full physics across the entire watershed. The [development roadmap](FLOW-ROADMAP.md) tracks those remaining checks.

Open **Water settings → Details → More details** to change bubbles, mist, wet edges, depth color, refraction, algae and sediment. These are local preferences. A managed shore supplies the moving wet line and heavy impact mist.

## Follow a plume

On a disposable copy with the gameplay build, stand on the deck and look into the water. Operator level 2 is required. Use `/flow composition 0 63 11` to read temperature, freshness, suspended material and algae. Try `/flow brush 0 63 11 4 silt 90`, then `/flow splash 0 63 11`. Follow the cloud from above and below. The current should carry some of it away. Calm water lets silt settle.

The brush acts on a disk of radius 0–8 within the managed shore. For a single column use `/flow mix 0 63 11 celsius 10`. Water temperature accepts −5 to 100 °C. Use whole percentages for `minerals`, `dissolved`, `organic`, `pollution`, `still`, `algae`, `silt` and `mud`. These edits leave water volume unchanged.

`/flow brush 0 63 11 2 add 128` pours up to 128 fresh units into each eligible column. Replace `add` with `remove` to withdraw water. Each supports 1–4,096 units per column and reports the actual signed transfer. Read `/flow surf` before and after. Edits persist, and restoring a backup is the way to recover the exact original state.

## Change a waterfall

Use a fresh showcase and run `/flow physics`. Leave the feed open. Compare `/flow tune discharge 4`, `/flow tune discharge 160` and `/flow tune discharge 885`. Give the water time to reach the pool at each setting. Set `/flow tune windx 70` to blow the fall sideways, then return it to 0. Use `/flow dryfall` to shut the feed and `/flow fall 0 175 -11` to reopen it.

| Operator control | Range | Initial value |
| --- | --- | --- |
| `discharge` | 1–4,096 units per step | 885 |
| `windx`, `windz` | −120 to 120 in tenths of a block per second | 0 |
| `gravity`, `viscosity`, `tension` | 40–150%, 5–500%, 0–250% | 100% |
| `tidecm`, `wavecm` | 0–150 and 0–650 hundredths of a block at the open sea | 16 and 315 |
| `weather`, `impact`, `intensity` | 0–250% storm wind, 0–300% impact response, 0–250% event drive | 100% |
| `frequency` | 0–24 opportunities per 24,000 shore steps in wet, stormy open water | 0 |

Try `/flow event vortex 0 63 11 8 95 160` for an eight-block whirlpool at 95% strength for 160 ticks. Substitute `crest`, `surge`, `drawdown` or `blast` for other wave patterns. Use radius 1–32, strength 1–250 and duration 1–1,200. A new command replaces the previous forcing. `/flow calm` ends that event and lets existing waves decay. Natural events start disabled. `/flow shoreeffect blast false` disables the water response to submerged explosions. The normal effects of explosives remain. See the [measured tank tests](flow-proof/cove/forcing.md).

### Split the waterfall in two

On a fresh test copy in Spectator mode, use `/flowstyle realistic`. Fly to (6.5, 126, 7.5) and face the water at (−0.5, 126.5, −7). With operator permissions run `/fill -5 125 -10 -1 125 -2 gold_block keep`. Wait for the new shelf to catch one side of the fall. Look down from the ledge and then fly to (6.5, 65, 7.5). Watch where the other stream lands.

To remove just this test shelf in the fresh world, run `/fill -5 125 -10 -1 125 -2 air replace gold_block`. Give the stream time to reach the lower pool. Check `/flow surf` for a rising step count and zero error. Do the experiment away from player builds.

# Cascade Cove

[Flow](Flow.md) · [Install the mod](FLOW-GUIDE.md) · [What we verified](flow-proof/cove/README.md) · [Roadmap](FLOW-ROADMAP.md)

Follow the river over a 112-block fall. You can swim behind the water, change its path or travel to the reservoir and open the gates above the village. The showcase is optional. Keep it separate from worlds you care about.

## Open the world

1. Use the gameplay build of Flow **0.2.0-alpha.1** with its matching Horizon build. This is a development version. Earlier packages and the client-only Visuals edition cannot run the showcase.
2. With the game stopped, extract `CascadeCove.zip` into the instance's `saves` folder. Check that the path ends in `saves/CascadeCove/level.dat`. Keep the `horizon-mod-data` folder inside that same save. Give an existing copy a different name first.
3. Load Cascade Cove in singleplayer. In multiplayer the server needs the world and every participant needs the matching gameplay mod. Use operator permissions for the experiment controls.
4. Open chat and enter `/flowmenu`. Choose **Explore** to start on the deck. The first water takes several seconds to fall from the lip. Use **Travel** to look around in Spectator. Return with **Back to deck**.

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

## Follow a plume

On a disposable copy with the development build, stand on the deck and look into the water. Operator level 2 is required. Use `/flow composition 0 63 11` to read temperature, freshness, suspended material and algae. Try `/flow brush 0 63 11 4 silt 90`, then `/flow splash 0 63 11`. Follow the cloud from above and below. The current should carry some of it away. Calm water lets silt settle.

The brush acts on a disk of radius 0–8 within the managed shore. For a single column use `/flow mix 0 63 11 celsius 10`. Water temperature accepts −5 to 100 °C. Use whole percentages for `minerals`, `dissolved`, `organic`, `pollution`, `still`, `algae`, `silt` and `mud`. These edits leave water volume unchanged.

`/flow brush 0 63 11 2 add 128` pours up to 128 fresh units into each eligible column. Replace `add` with `remove` to withdraw water. Each supports 1–4,096 units per column and reports the actual signed transfer. Read `/flow surf` before and after. Edits persist, and restoring a backup is the way to recover the exact original state.

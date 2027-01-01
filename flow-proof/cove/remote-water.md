# Water after the last player leaves

This branch tests [decision 29](../../Flow.md#29-water-beyond-loaded-chunks). It follows the first Cascade Cove package. That package can continue a managed dam or laboratory away from the player. Its large waterfall still pauses at an unloaded edge.

## How to check it

[Current field runner](../../tools/flow_expedition.py) · [Numerical control](unit-remote.txt) · [Ridge route](ridge.md)

### Repeatable trips with stock Horizon

Use separate empty output paths. The runner installs [the public world](https://github.com/TheApple05/Flow/releases/download/v0.2.0-alpha.1/CascadeCove.zip) into a new profile, caps offscreen rendering at 24 FPS and never opens an existing save. Use the game client, control executable and assets from the same stock Horizon build as the mod installation. Use the Python dependencies from [the world generator](../../tools/flow_cove.py).

```powershell
python tools/flow_expedition.py --client $client --ctl $ctl --resources $resources --showcase $cove --output $near --route loaded --ticks 360
python tools/flow_expedition.py --client $client --ctl $ctl --resources $resources --showcase $cove --output $away --route distant --ticks 360
python tools/flow_expedition.py --client $client --ctl $ctl --resources $resources --showcase $cove --output $ridge --route ridge --lod 32
```

For three full in-game days set `--ticks 72000` on both waterfall routes. Each batch requests at most 1,200 server ticks. The checks use the actual clock interval including any ticks between observations. Compare the feed per step, the interval balance, shelf water, impacts and recovery. Measure ocean exchanges separately. The two routes can have different start and end ticks. Do not compare final water levels as if they occurred at the same tick.

After a normal close, the runner reads the saved water without asking the server for its total. It starts a second process from that save and checks that the remote clock stops when the player returns. Both the normal and distant intervals exercise the spring throughout the trip. A ridge observation requires a supported cliff and a positive draw count. The counters alone cannot show whether the cliff and water look connected. Inspect the views at full size. The CLI checks below remain available inside an existing **test** session.

### Single-session checks

1. Use a new copy of the [showcase](world.json) in the combined development build. Start near the main fall. Run `/flow surf`. The first survey should reach `mapped=1` before departure.
2. Run `python tools/flow_cove_run.py --distant --ctl PATH --socket ENDPOINT --out travel.json --disposable`. The test places a stone shelf, waits for it to hold water and moves the observer 1,500 blocks away. It never requests a chunk ticket. It requires the server to report **distant**. Staying loaded fails the exercise.
3. During a continuous distant interval, the shore step and remote step counts must advance together. Spring input must equal 885 units per simulated step. The overhead pool must keep receiving impacts while block writes and outgoing shore bytes stay fixed. After returning, remove the shelf and check for a lower impact, a fresh survey and no extra remote steps.
4. After an orderly shutdown, run `python tools/flow_water_check.py PATH_TO_SHORE_BIN`. This reconstructs the ledger separately. Compare total, incoming and outgoing water, elevated storage, steps and map status with the last server report. Allow for any actual ticks between sampling and shutdown.

## What is covered

The [official SDK run](unit-remote.txt) passed 154 tests. The dam control compares loaded flow with a separate distant basin for 18,000 hydraulic phases at four game ticks per phase. The first downstream arrival and three daily water maps agree. Two save and restore cycles interrupt the distant run. This comparison uses a fixed supply and dry weather.

The shore test uses a 112-block fall and a known obstacle. It advances a second copy for 220 steps with nobody present and restores it while the shelf is wet. Both serialized states agree after matching their diagnostic counters. Other cases cover incomplete maps, malformed headers, negative chunk coordinates and a shelf at the last column.

## Limits

The [terrain survey](../../flow/src/shore/relief.rs) reads one resident chunk at a time. A complete map uses 27,360 bytes for the 32 by 40 patch from relative elevation 10 to 180, clipped to world height. A changed overhead block invalidates the affected chunk. If any surface edits or survey work remain unresolved, the patch reports **waiting** and holds its water. No extra supply is credited for paused time. Solid overhead blocks use whole-block collision.

The server advances one active patch on its usual clock, with the same airborne limit and weather inputs. While unloaded, it skips local body contacts, mod callbacks and block projection. Players in range may receive [a reduced view](ridge.md). At the 1,500-block observation point, no shore snapshots are sent. The lower surface returns to the world at up to 36 block writes per tick. The optional FCS7 header stores the remote count and only a complete terrain map. Older shores start with no map. Keep a backup before upgrading because older builds cannot read FCS7.

The SDK exercise does not prove a gameplay unload, the cost of the survey, or terrain changes made by an external editor. Long rivers, multiple simultaneous shore patches and days of changing weather still need matched measurements.

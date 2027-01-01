# The planted pool

This experiment runs on the server in a managed shore. It follows the [cutout repair](vegetation.md). A clear view of the plant, its influence on the current and the movement of the blades are three separate checks.

## Seagrass and kelp

The [shore survey](../../flow/src/shore.rs) counts consecutive seagrass and kelp blocks starting on the bed. The water around each stem is already present. A newly placed stem changes resistance. Removing it leaves the water in the column. A loaded shore from an earlier build gets at most one 32-column row of root checks per tick. An unavailable cell pauses the survey at that cell. The survey never reconstructs the water from rounded blocks.

At a shared edge, the [solver](../../flow/src/surf.rs) averages the submerged height on both sides above the higher bed and divides by the flowing depth. The resistance term scales with that fraction and the current relative to the bed. In shallow water a meadow slows the whole stream. In deep water a short shoot leaves room for a faster layer above it.

[Luhar and Nepf's experiments with flexible blades](https://dspace.mit.edu/entities/publication/1a8d145b-fca7-41b1-90ca-c127f9aad631) informed the change of slope. With speed `u` in blocks per second the drag acceleration scales as `u² / cbrt(1 + (u / 0.85)²)`. Strong currents bend flexible leaves and reduce the area they present to the water. The scale and coefficients are game parameters. Each column still has a single mean velocity. On a section rebuild, [the terrain renderer](../../flow/src/terrain.rs) bends the tips of seagrass, tall grass and kelp in the direction of the damped current. Roots and joints stay fixed. Each sprite retains both faces, light and resource-pack animation. A change in velocity alone never requests a section rebuild. The angle can remain stale between rebuilds. Compare the tips during flow reversal before deciding whether this cadence is acceptable.

The optional `FCS 09` prefix contains a two-byte little-endian cursor and one unsigned height per column. The older relief, breaking crest and body records follow in the same order. The [independent reader](../../tools/flow_water_check.py) reports `plants` and `surveyed`. Synthetic prefixes on four saved captures spanning shelf, boat and distant collision records preserved all original water measurements in twelve comparisons. The reader rejected twelve malformed variants with an overlong cursor, excessive stem height or missing byte. The network snapshot is unchanged. Use a backup to go back to an older build.

## Fish

Cod, salmon, tropical fish and pufferfish displace water. Each tail beat pushes back against the surrounding current. Bottom strokes lift a finite amount of deposited sediment. A fish near the surface leaves a stronger wake. Swimming fish do not use boots, retain a sleeve film or leave prints.

[Schooling fish under attack](https://pubmed.ncbi.nlm.nih.gov/23776547/) describes consistent early and late responders. Flow gives each fish a brief response delay. A nearby splash can startle a fish and its turn can reach neighbors once. Dry columns and steps above the water block the signal. A fish turns along a bank when the escape path is dry. The server keeps at most 32 recent signals and 128 cooldowns. No entity handle or reaction is reloaded with the world.

## Reproduce the game check

Use a new, empty creative Overworld and the matching gameplay package. [This test](../../tools/flow_habitat.py) overwrites a pool high above the ground, changes the weather, moves the player and adds six fish.

```sh
python tools/flow_habitat.py --ctl horizon-ctl --socket <socket> --out pool.json --disposable
```

The pool starts with 21 shoots and 867 blocks of water. Cut one, replant it and splash in the school with currents disabled and then enabled. Compare `/flow surf` readings for plants, turns, tail wakes, body volume and conservation. Reopen the world, compare the saved cursor and volume, then repeat on two clients. Inspect movement underwater at normal speed. The independent reader tests cover the format only. Run the Rust tests and gameplay trial on this exact candidate before claiming in-game behavior.

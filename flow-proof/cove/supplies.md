# Trying a conversion on a world copy

This describes the development branch. These commands require a Flow server operator in the Overworld. They are absent from the public alpha 3 package. For the original clients and server see the [alpha guide](../../FLOW-GUIDE.md).

## Keep a way back

1. Stop the server or leave the world. Save a complete, separate copy of the world, including all dimensions, level records, attachments and `horizon-mod-data`. Test the copy with the original build before changing it.
2. Use the copy in an isolated instance. Keep the master simulation and broad automatic physics off while walking the route. Check the source, the spillway and the receiving pool, including shafts, machinery and the outer banks.
3. Use the read-only preview below. Keep an uncertain feature on ordinary rules. Activate one small, well understood area at a time. The old `/flow region` command directly selects a finite test box and bypasses supply review. Use it for new, isolated experiments only.
4. To abandon a conversion, stop the instance, set the edited world aside and restore the **whole** unmodified copy together with its previous mod configuration. Never combine new terrain with old water records. Disabling the simulation stops further processing. It cannot reverse a flood or rebuild a removed spring.

## Read the water before applying changes

Include the bed, banks and one block of air above the feature in a loaded selection of at most 4,096 blocks. All coordinates below come from the [disposable fixture](../../tools/flow_review.py).

```text
/flow preview -13 217 -3 3 234 3
/flow inspect 1
```

A preview reports the initial storage in eighths of a block, the connected bodies, moving and falling cells and likely upstream supplies. The list starts at 1. Only a full source at the head of a descending column or next to a strong outgoing current qualifies as a candidate. A still pool, the route and the foot of a waterfall receive no automatic supply. Sizing is an estimate. An ordinary bucket placed after conversion adds only its own water.

The scanner flags incomplete borders, multiple or missing supplies, possible ocean connections, small generator patterns and signs of builds. It looks for common farm, elevator, redstone and decorative blocks. It cannot recognize every build or infer ownership from terrain. A flag blocks automatic adoption. A clear preview still requires an operator decision. Flow checks both the invoking entity and a fresh copy of the scanned block states before accepting the plan.

| Command | Result |
| --- | --- |
| `/flow keep` | Save this previewed box as a vanilla exception. Up to 32 separate sites can be protected. The automatic solver cannot move water through a protected cell. |
| `/flow kept 1` | Show the first saved exception. |
| `/flow release 8 229 0` | Remove the exception containing the point. This does not select a new simulation. |
| `/flow proposal 2` | Read the second proposed feed and estimated rate without changing anything. |
| `/flow adoptfeeds balanced` | After checking each proposal, protect multiple inlets in the same connected body. The only warning must be multiple feeds. |
| `/flow adopt balanced` | Start a finite region with the reviewed feeds, currents, buoyancy, rocking and impact surges. Automatic physics outside it turns off. |
| `/flow adopt custom` | Explicitly accept the selected bounds, including warnings. Start with no inferred supplies. Add the desired individual feeds. |
| `/flow feed 1` | Inspect the first active supply and its rate. |
| `/flow rate -12 229 0 2` | Supply at most two eighths every four game ticks at that point. Use 1–8. The inlet cannot inject through a solid obstruction or overfill the cell. |
| `/flow recharge -12 229 0 2` | Keep a dry supply of up to two eighths per step, with a bonus from finite groundwater. Accepts 1–7. Inspect with `/flow feed 1`. |
| `/flow remove -12 229 0` | Stop this supply without deleting water already present. |
| `/flow rules` | Read the current preset and count of protected areas. |
| `/flow mode realistic` then `/flow apply realistic` | Review consequences, then change the selected basin. Use the same operator for both commands. |

Visual and enhanced modes preserve vanilla mechanics. Enhanced also sends nearby visible bodies' wake impulses to other players. Balanced keeps survival risks off. Realistic adds weather, groundwater, freezing and undertow. Simulation also enables capsize, drowning and pressure. Custom retains individual settings. Use `/flow effect` to change a rule independently. The dedicated showcase sites use their own bounded physics and switches.

## Where two streams meet

The survey follows surface height and flow strength downstream from each plausible head. A spring in a cave can sit below the mountain spring feeding the same river. The full surface of a pool under a fall counts as a receiving pool even if it has an outlet. A branch running into the river without a visible head, a cut through the water at any face or a nearby mechanism blocks automatic conversion.

Use `/flow proposal 1`, `/flow proposal 2` and so on. Compare each location in the world. A common pool can also connect unrelated builds. When uncertain, use `/flow keep`. On a backup, `/flow adoptfeeds balanced` accepts a reviewed multi-feed plan with up to 128 supplies and no other warnings. Realistic and Simulation can also use this command. A fresh survey must match the original plan. Use `/flow feed 1` to check the active springs and `/flow remove <pos>` to release an individual one. The removed supply stays off until an owner adds it again or chooses a new survey.

The [two-tributary replay](../../tools/flow_tributaries.py) builds two vanilla falls on opposite sides of a valley. Run it on a new creative world, restart the same copy and pass `--resume`. It checks the two source locations, an edit during review, a redstone warning, persistence after removing the upper feed and water balance after shutting the lower one. This fixture changes terrain. A naturally generated cave remains a separate check.

## Limits and evidence

The version 5 world record includes a length for the policy settings. A cut through the last region, exclusion or spring now fails the read. Flow still reads earlier records and keeps a world with missing optional data usable. If a displaced-water file exists but cannot be read, Flow stops changing water. Preserve the save and restore the file from a known good backup before resuming.

The graph tests cover a single upstream feed, two finite pools, a fall, an uncertain fountain, a farm, machinery, an elevator, an ocean-like boundary and a generator. A scan is local. It cannot survey unloaded terrain, prove that a biome is an ocean inlet or authorize a world-wide conversion. The existing broad `/flow auto true` switch is still experimental. It can affect unreviewed water elsewhere. Leave it off on existing builds.

Run the live regression only on an empty disposable world. It overwrites the test area.

```text
python tools/flow_review.py --ctl PATH_TO_HORIZON_CTL --socket CONTROL_SOCKET --disposable --out conversion.json
```

Stop the world and reopen the same copy. The next run checks whether the fountain exemption and the rate of the restored source survived. It dams the channel, switches off the source, measures the water on both sides and releases the dam. Water downstream must increase without any additional supply. Finally it reopens the spring.

```text
python tools/flow_review.py --ctl PATH_TO_HORIZON_CTL --socket CONTROL_SOCKET --disposable --resume --out diversion.json
```

## Seasonal springs

An owner can protect a stream during drought and still let it swell after rain. Realistic and Simulation adoption set up this behavior for approved spring rates below eight. Balanced keeps fixed rates. Custom creates no automatic feed. Changing a mode later leaves the owner's individual feeds intact.

Every four ticks the inlet can supply its dry rate, limited by space. Once a second an enabled spring can add another one, two or three eighths at low, medium or high aquifer levels. This extra water comes from the same finite store as seeps. The simulation leaves room for the dry rate, rotates the first eligible outlet, and spends nothing at a blocked or full inlet. Pausing groundwater preserves the dry rate. This works in the loaded and distant solver paths. Recharge currently depends on one sampled column per second and a single aquifer per region.

The `supplied` counter includes internal transfers to surface water. In a closed test tank without evaporation, measure the external spring contribution as the increase in surface water plus the change in groundwater and snow, less new precipitation. A recharge feed uses a new region record. Restore a backup to go back to an earlier version.

The isolated solver tests drained 16 stored eighths alongside 40 units of dry supply, split a two-unit thaw between two outlets, and rejected out-of-range save data. The full server, travel and multiplayer checks are pending. This live check edits a disposable world near the origin.

```text
python tools/flow_seasons.py --ctl PATH_TO_HORIZON_CTL --socket CONTROL_SOCKET --disposable --only recharge --out recharge.json
```

## Rainfall, infiltration and heat

Stand in an ordinary test basin. Use `/flow weather` to read its rules and counters. The following choices belong to the selected region. They survive saving and reopening the world. Replacing a selection with `/flow region` restores the defaults. Both flooding and drought start off. Use a fresh backup before enabling either.

| Operator command | What changes |
| --- | --- |
| `/flow effect rain true` and `/flow effect groundwater true` | Exposed soil can capture precipitation. Groundwater supplies seeps and supplements protected springs. |
| `/flow effect flooding true` | Accepted excess on dry ground enters the water simulation and can run downhill. Disabling flooding prevents this extra runoff. Rain can still land directly on existing water. |
| `/flow effect drought true` | A hot, sunny sample can take an eighth from the aquifer every ten visits to an exposed column. The base supply at each protected inlet remains available. |
| `/flow climate intensity 1` | The default multiplier offers one eighth during rain or snow and two during thunder. |
| `/flow climate absorption 2` | At the default, gravel can take four eighths, sand three, dirt or grass two and clay or mud one every other visit. Rock takes none. Absorption slows at three quarters of capacity. |
| `/flow climate replenishment 4` | Set a separate ceiling on what reaches the aquifer per sample. |
| `/flow climate melt 1` | With `/flow effect snowmelt true`, spend up to this many stored eighths on a warm visit. Snow stays in storage if it cannot fit. |
| `/flow climate evaporation 1` | With `/flow effect evaporation true`, remove up to this many eighths from exposed water every thirty visits in hot sun. |

Climate numbers accept 0–4. A value of zero suppresses that process. Each second the solver samples one column. The loaded server records soil, exposure, temperature and biome precipitation in small batches. The distant solver reads that map and global weather without loading chunks. After an edit, a column awaiting a survey receives no weather input. A change to a distant roof or biome takes effect when the area is surveyed again.

The basin snapshot saves this map and the water totals. `precipitation` counts accepted new rain and snow, `curtailed` counts rejected input. Infiltration, discharge and runoff describe paths through the system. Adding these counters to precipitation would count water twice. Track evaporation, drought loss and ocean return separately. These settings and counters apply to managed block-water basins. The fine surface at the Cove has its own controls.

Thirty isolated tests covered these paths, including an accounting check at every second of three simulated game days. The scripted integrated test builds two adjacent columns with one under a roof. It measures new water directly on the client, then switches the biome to a hot desert and checks what the aquifer lost. Live results on this version are pending.

```text
python tools/flow_seasons.py --ctl PATH_TO_HORIZON_CTL --socket CONTROL_SOCKET --disposable --only rainfall --out rainfall.json
```

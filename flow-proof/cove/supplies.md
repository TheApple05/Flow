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
| `/flow adopt balanced` | Start a finite region with the reviewed feeds, currents, buoyancy, rocking and impact surges. Automatic physics outside it turns off. |
| `/flow adopt custom` | Explicitly accept the selected bounds, including warnings. Start with no inferred supplies. Add the desired individual feeds. |
| `/flow feed 1` | Inspect the first active supply and its rate. |
| `/flow rate -12 229 0 2` | Supply at most two eighths every four game ticks at that point. Use 1–8. The inlet cannot inject through a solid obstruction or overfill the cell. |
| `/flow remove -12 229 0` | Stop this supply without deleting water already present. |
| `/flow rules` | Read the current preset and count of protected areas. |
| `/flow mode realistic` then `/flow apply realistic` | Review consequences, then change the selected basin. Use the same operator for both commands. |

Visual and enhanced modes preserve vanilla mechanics. Enhanced also sends nearby visible bodies' wake impulses to other players. Balanced keeps survival risks off. Realistic adds weather, groundwater, freezing and undertow. Simulation also enables capsize, drowning and pressure. Custom retains individual settings. Use `/flow effect` to change a rule independently. The dedicated showcase sites use their own bounded physics and switches.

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

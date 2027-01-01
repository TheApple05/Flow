# Waterfall supply, wind and impulse tests

[Operator controls](../../FLOW-SHOWCASE.md#change-a-waterfall) · [Solver](../../flow/src/surf.rs) · [Forcing](../../flow/src/forcing.rs) · [Save reader](../../tools/flow_water_check.py)

## First impact from a controlled drop

The [wind and gravity test](../../flow/src/surf.rs) runs a sealed 32 × 40 basin with three full blocks of water per column. The mouth opens at local (16.5, 112, 1.5). The supply is 54 units per step, each step is 0.05 seconds and a block is 4,096 units. The surface starts at zero. Coordinates record the first intersecting substep, which can lie just under the surface.

| Wind in X (blocks/s) | Gravity | First impact (ticks) | Impact X | Supplied | Ending storage |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 0 | 100% | 94 | 16.5034 | 5,076 | 15,733,716 |
| +7 | 100% | 94 | 25.8820 | 5,076 | 15,733,716 |
| −7 | 100% | 94 | 7.1229 | 5,076 | 15,733,716 |
| 0 | 150% | 77 | 16.5028 | 4,158 | 15,732,798 |
| 0 | 40% | 146 | 16.5053 | 7,884 | 15,736,524 |

Each row started at **15,728,640 units**. The ledger includes airborne water, so it balances even though most water is still falling. Run the Rust test named `wind_bends_a_thin_fall_and_gravity_changes_arrival_time` with `--nocapture` for the table inputs. This is an isolated simulation in a level tank. The real Cove has uneven terrain, a broader fall and an open sea.

## Other checks

- Discharges of 1, 14, 84, 85, 354, 355, 885 and 4,096 delivered exactly 30 steps of supply. Low settings release discrete drops. Wider flows split into three and then five independent threads. At the airborne parcel limit a step can withhold supply. Only admitted volume enters the ledger.
- A crest, surge, whirlpool, drawdown followed by a surge, and outward pulse each produced currents in a sealed tank. All five expired on time and preserved total storage. A submerged impulse excited cells on opposite sides of the blast in opposite directions. The same impulse above the water or below the bed did nothing.
- An in-flight save carried a 741-unit source and a vortex with 50 ticks remaining. On reload the next step was identical. Older save formats initialize the missing controls. FCS4 requires the new reader.
- The separate chemistry, optics and forcing suite passed 36 checks including an earlier live save. The stock SDK accepted the hook types with warnings denied. Naga compiled the new waterfall shader. The real TNT hook, surface controls, weather, moving plume, sound and comparisons across clients require independent in-game checks.

## Scope

The tide is a local sinusoidal open boundary with a 12,000-step period. Wind drives exposed faces and falling parcels. The forcing controls act on the managed shore, including its vertical curtain. A flat tank does not establish behavior throughout a long river, a whole ocean or a remote valley. A crest height limit applies to the imposed offshore signal. Interference, reflected waves and displaced water inside the basin can exceed that signal. No wave deletes water to meet the requested height.

## Repeat on a copy of the showcase

Run the [live forcing exercise](../../tools/flow_forcing.py) with an operator on an isolated world. The [plume exercise](../../tools/flow_plume.py) also changes water composition. Start from a fresh copy for comparisons. Both scripts store the readings before checking them and refuse to overwrite an existing report. The optional `--lockkeeper` argument on the second command requires the matching [example mod](../../flow-examples/README.md).

```sh
python tools/flow_forcing.py --disposable --ctl CTL --socket ENDPOINT --out forcing.json
python tools/flow_plume.py --disposable --ctl CTL --socket ENDPOINT --out plume.json
```

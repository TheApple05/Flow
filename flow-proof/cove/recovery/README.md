# Catching the waterfall

**The stalled spring recovered on unmodified Horizon.** In a separate two-player test, a pool 63 blocks above the sea survived a server restart. Both players saw it empty when the shelf came down.

[Trial history](../README.md) · [Flow source](https://github.com/TheApple05/Flow/tree/2676f816eb5a21794f4272f43737579490c6f505/flow) · [Package identities](launcher.json) · [131 SDK tests](../unit-2676f81.txt)

## Replay on stock Horizon

The portable package ran on the distributed Windows client, nightly `66610a2`, with the generated [Cascade Cove](../world.json), Smooth, Auto, noon and clear weather. We used a disposable copy and restored the stalled `shore.bin` at step 1,430. The server had once stopped the spring with all 1,024 samples occupied. See the [earlier failure](../README.md#first-native-packages).

| At the base of the fall | Looking across the new shelf |
| --- | --- |
| ![Water descending into the inlet](approach.png) | ![Elevated pool after adding a stone shelf](pool.png) |
| ![Water falling in scattered trails below the shelf](diverted.png) | ![Surface geometry with optical effects off](geometry.png) |

The first control attempt arrived before the socket was ready. A later attempt caught a delayed response to the client settings command. We removed the shelf, fixed the test to wait for fresh feedback and repeated the full intervention in the same session. This accounts for the difference between the [save interval and the measured intervention](saved-water.json).

| Observation | Result |
| --- | --- |
| Disk to disk | Steps 1,430 to 3,484. The spring supplied 2,109,840 − 292,050 = 1,817,790 units, exactly 885 per step. |
| Complete shelf test | 1,027 consecutive steps. Impact relative to sea level rose from 0.76 to 63.26 blocks, then returned to 0.29 after removal. |
| At the elevated gauge | Water depth reached 0.497 blocks at (0, 126, −6). The shelf held 198 stone blocks across two layers. |
| Final ledger | 13,070,336 initial + 2,109,840 supplied + 30,834,428 seawater in − 31,884,557 out − 6,685 recorded edits = 14,123,362 stored. No rain, evaporation or held reserve. |

The shore uses 4,096 units per block. We restored its saved state onto a fresh world copy. The block projection recorded an edit adjustment during the first part of this recovery. The counter stayed at −6,685 throughout the complete intervention. The shutdown file was decoded with [an independent reader](../../../tools/flow_water_check.py). This checks the water accounts. A sealed test with matching world blocks follows below.

![The fall reaches the pool again after the shelf comes out](restored.png)

The elevated film looks too turquoise over stone. In the diverted view, the falling water separates into isolated drops too soon. The plain geometry view shows a gap near the impact. These remain visual targets. The offscreen client was capped for inspection and audio was disabled. Use separate uncapped runs for timing.

## Two players on the native package

The stock launcher built the client and server from the same project. Both embedded the source digest `a79abd955a8b694dad702efe4811a114c3b03190688521264b772e062fe16aaa`. The [dedicated test](two-players.json) ran on loopback with two separate clients.

- **Gates.** Both players took turns. During the flood their first readings differed because the visits occurred at different ticks. After the second closure they agreed on 705 eighths of a block downstream at the village and 164 at the lab. The totals stayed at 4,488 and 800 eighths.
- **Travel.** The lab advanced from 25 to 124 distant phases. Its sleep count rose from 21 to 120. It still held 800 on return and the restart report recorded three reunions. This covers the managed lab. The [distant waterfall](https://github.com/TheApple05/Flow/blob/418ce105b803c2ede515c12a170dc6445f0eb751/flow-proof/cove/remote-water.md) is a separate development build.
- **Restart.** After closing the ocean and spring, 14,140,819 units remained. The same total survived an orderly shutdown, restart and release. Before and after reopening, both clients measured 109,731 freshwater units in 63 cells on the tray. The disk reader found that exact amount, plus two units elsewhere on high rocks. After the supports came out, both tray readings were zero.
- **Permissions.** A visitor retained local Voxel and Smooth controls. The spring continued through the visitor's stop request. After the operator role was restored, the same client could stop and restart the supply.

## Repeating the checks

Use the [installation guide](../../../FLOW-GUIDE.md) and copies you can discard. On an already running integrated client, use `tools/flow_cove_run.py --shelf --ctl CTL --socket ENDPOINT --out shelf.json --frames NEW_DIRECTORY --disposable`. Starting with a fresh world exercises the intervention without the historical saturation. Capture the stopped world's shore state with `tools/flow_water_check.py`.

For multiplayer use [flow_loopback.py](../../../tools/flow_loopback.py) with `--showcase CascadeCove.zip --permissions`, separate `--client`, `--server`, `--resources` and `--ctl` paths, an isolated authorized server configuration in `--config` and a new `--output` directory. See [the scenario](../../../tools/flow_cove_server.py). Keep the test server on loopback.

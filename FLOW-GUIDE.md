# Try Flow on a disposable world

**Experimental 0.1.0-alpha.3** · [Flow.hmod](https://github.com/TheApple05/Flow/releases/download/v0.1.0-alpha.3/Flow.hmod) · [SHA-256](https://github.com/TheApple05/Flow/releases/download/v0.1.0-alpha.3/SHA256SUMS.txt) · [Results](flow-proof/README.md)

Flow changes real water blocks in the Overworld. Regional control and automatic simulation are separate options. Both start inactive. With the server stopped, back up the whole save and use a copy. Enclose the selected volume. Ordinary water from outside can refill a leak.

**Performance warning.** Public alpha 3 measured 25.16% lower average FPS with a closed gate and 24.49% lower during opening in one uncapped Windows test. Even the control launcher build with an empty mod measured substantially below the stock executable in a light offscreen scene. See the [benchmark report](flow-proof/uncapped.md). Do not assume performance parity on any hardware.

## Install

1. Use a separate Horizon 26.4.1 instance with [Windows SDK 66610a2](https://github.com/horizon-rust/horizon/releases/tag/sdk-66610a21ef0f07dd79a9c333f58d96a10c3b4186), the only build tested.
2. Download the package, then compare `Get-FileHash .\Flow.hmod -Algorithm SHA256` against the release checksum. Review the contents. Native code runs with your account permissions. Copying an archive into the mods folder alone did not enable it in our launcher.
3. Use the [stock launcher](https://github.com/horizon-rust/horizon/blob/main/docs/modding/src/how-to/native-mods.md) with the extracted package. The following commands assume Python 3 and the launcher are on PATH. Use a new folder and instance. Start that instance after the build. Repeat for each player.

```powershell
python -m zipfile -e Flow.hmod FlowPackage
horizon-launcher instance create PublicFlow
horizon-launcher instance version PublicFlow nightly-2026-12-30-66610a2
horizon-launcher native-build FlowPackage --instance PublicFlow --version nightly-2026-12-30-66610a2 --trust-native-code
```

4. For a server, use the launcher native server export. After review, run `horizon-launcher native-build PATH_TO_EXTRACTED_MOD --server-output EMPTY_DIRECTORY --version nightly-2026-12-30-66610a2 --trust-native-code`. Point `engine.path` in the server’s `server.toml` at the exported `horizon-engine.exe`. Follow normal server setup including the EULA. Use the same gameplay version on the server and clients. See the [two-player gate, flood and restart test](flow-proof/dedicated.md).

## Servers without Flow

Use [Flow-Visuals.hmod](https://github.com/TheApple05/Flow/releases/download/v0.1.0-alpha.3/Flow-Visuals.hmod) in a separate client instance for these servers. It contains the same local shaders and style commands. It has no solver or server commands. The two packages share an ID and cannot be combined. A stock Horizon server rejects the full gameplay package even if its water simulation is off. Other servers may have their own mod policies.

After verifying and reviewing the visuals package, use the same steps with a new instance.

```powershell
python -m zipfile -e Flow-Visuals.hmod VisualPackage
horizon-launcher instance create FlowVisuals
horizon-launcher instance version FlowVisuals nightly-2026-12-30-66610a2
horizon-launcher native-build VisualPackage --instance FlowVisuals --version nightly-2026-12-30-66610a2 --trust-native-code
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

## Controls and recovery

- Operator level 2 controls simulation. `/flow region <min> <max>` selects up to 4,096 cells including solids. Reselecting clears sources. `/flow ocean <pos>` creates a fixed-level inlet that can take water back.
- Use `/flow effect NAME true` or `false`. Currents, boats, float and sink start on. Also available by opt-in are `undertow`, `rocking`, `capsize`, `drowning`, `pressure`, `surge`, `rain`, `snowmelt`, `groundwater`, `evaporation` and `freeze`. Use lowercase names. Freezing can turn exposed cold water beside a bank into normal ice, at most one block per second. The frozen counter records eighths converted during this activation. Ice stays in the save. Capsize can eject riders. Boat rotation is unavailable. Drowning can consume extra air in fast water. Pressure modifies underwater knockback. Surge enables transient waves. Snow and groundwater are separate saved reserves. `/flow seep <pos>` draws from finite groundwater when enabled.
- Local styles use `/flowstyle smooth`, `realistic`, `voxel` or `off`. These effects overlay normal water. Use `/flowstyle quality auto`, `low`, `medium` or `high`. Auto follows the client's graphics options. Use `/flowstyle status` to check shader availability. `/flowstyle reset` restores defaults.
- Toggle a local effect with `/flowstyle effect NAME true` or `false`. Names are `biome`, `depth`, `transparency`, `refraction`, `underwater`, `caustics`, `sediment`, `mud`, `algae`, `storms`, `foam`, `ripples` and `spray`.
- **Use automatic physics only on a throwaway copy.** `/flow auto true` processes local water ticks and changed blocks throughout the loaded Overworld outside the region. `/flow auto false` stops this. `/flow wake <pos>` wakes a sleeping patch. Scans stop at unloaded chunks and protect existing falling states and submerged ocean-biome cells. Those checks cannot identify every connected river, fountain, ocean or spring. Water may drain, existing flows may stop and transient queues are lost at shutdown. Use regional mode for explicit supplies.
- The automatic displacement reserve keeps up to 4,096 pending edits while there is no room nearby. A save stores held volume. Watch `reserve` for held eighths and `skipped` for a full work queue. If either persists, check the surrounding blocks, make room and wake the location. Do not remove the mod until the reserve is empty.
- In automatic mode an operator can give an ocean inlet permission to supply water with `/flow coast <pos> true`. Use an existing deep, open, natural surface at sea level, outside the selected region. This checks the generated terrain and present water. It does not prove that a bay still connects to the sea. Sealing a gate cuts off the canal. Revoke the inlet with `/flow coast <pos> false` before altering the coast. This permission is saved by coordinate. Check `coast_in` and `coast_out` separately from regional counters.
- `/flow disable` hands water back to Horizon and resets counters. `/flow enable` reads current water. Sources persist. Turn off the local style separately.
- To uninstall, disable Flow, save, exit, remove the mod from the instance and rebuild without it. Use a matching clean server export. Horizon can warn about the missing mod. Water changes immediately under ordinary rules. On a copy, this occurred even during disable and re-enable. To undo a flood restore the whole backup. Upgrade from an earlier alpha on a copy only. Alpha 2 and later write settings that earlier versions may not understand. Keep a pre-upgrade copy.

Only air and simple water participate. Waterlogged shapes and other blocks act as walls. A full sealed region with nowhere to put displaced water can halt with a write error. Inspect the tank and make space before restarting. Avoid selecting an existing river or fountain. This version cannot identify all natural supplies. See [remaining work](FLOW-ROADMAP.md).

## Rebuild

Use the [official CLI](https://github.com/horizon-rust/horizon/blob/main/docs/modding/src/tutorials/01-setup.md) in the `flow` directory and run `cargo horizon-mod build`, then `cargo horizon-mod check target/horizon-mod/flow.hmod`. The manifest pins the SDK. No engine checkout is required. To build the client-only project instead, run `python tools/flow_visuals.py FlowVisuals` from the archive root, then build inside the new directory.

# Try Flow on a disposable world

**Experimental 0.1.0-alpha.2** · [Flow.hmod](https://github.com/TheApple05/Flow/releases/download/v0.1.0-alpha.2/Flow.hmod) · [SHA-256](https://github.com/TheApple05/Flow/releases/download/v0.1.0-alpha.2/SHA256SUMS.txt) · [Results](flow-proof/README.md)

Flow changes real water blocks in the Overworld. Regional control and automatic simulation are separate options. Both start inactive. With the server stopped, back up the whole save and use a copy. Enclose the selected volume. Ordinary water from outside can refill a leak.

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

4. For a server, use the launcher native server export. After review, run `horizon-launcher native-build PATH_TO_EXTRACTED_MOD --server-output EMPTY_DIRECTORY --version nightly-2026-12-30-66610a2 --trust-native-code`. Follow normal server setup including the EULA. The dedicated server reopened a saved dam, simulated the spring and responded to commands. Two-client evidence covers a prior integrated LAN build.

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
- Use `/flow effect NAME true` or `false`. Currents, boats, float and sink start on. Also available by opt-in are `undertow`, `rocking`, `capsize`, `drowning`, `pressure`, `surge`, `rain`, `snowmelt`, `groundwater` and `evaporation`. Use lowercase names. Capsize can eject riders. Boat rotation is unavailable. Drowning can consume extra air in fast water. Pressure modifies underwater knockback. Surge enables transient waves. Snow and groundwater are separate saved reserves. `/flow seep <pos>` draws from finite groundwater when enabled.
- Local styles use `/flowstyle smooth`, `realistic`, `voxel` or `off`. These effects overlay normal water. Use `/flowstyle quality auto`, `low`, `medium` or `high`. Auto follows the client's graphics options. Use `/flowstyle status` to check shader availability. `/flowstyle reset` restores defaults.
- Toggle a local effect with `/flowstyle effect NAME true` or `false`. Names are `biome`, `depth`, `transparency`, `refraction`, `underwater`, `caustics`, `sediment`, `mud`, `algae`, `storms`, `foam`, `ripples` and `spray`.
- **Use automatic physics only on a throwaway copy.** `/flow auto true` processes local water ticks and changed blocks throughout the loaded Overworld outside the region. `/flow auto false` stops this. `/flow wake <pos>` wakes a sleeping patch. Scans stop at unloaded chunks and protect existing falling states and submerged ocean-biome cells. Those checks cannot identify every connected river, fountain, ocean or spring. Water may drain, existing flows may stop and transient queues are lost at shutdown. Use regional mode for explicit supplies.
- `/flow disable` hands water back to Horizon and resets counters. `/flow enable` reads current water. Sources persist. Turn off the local style separately.
- To uninstall, disable Flow, save, exit, remove the mod from the instance and rebuild without it. Use a matching clean server export. Horizon can warn about the missing mod. Water changes immediately under ordinary rules. On a copy, this occurred even during disable and re-enable. To undo a flood restore the whole backup. Upgrade from alpha 1 on a copy only. Once alpha 2 saves settings, the older mod cannot read them.

Only air and simple water participate. Waterlogged shapes and other blocks act as walls. A full sealed region with nowhere to put displaced water can halt with a write error. Inspect the tank and make space before restarting. Avoid selecting an existing river or fountain. This version cannot identify all natural supplies. See [remaining work](FLOW-ROADMAP.md).

## Rebuild

Use the [official CLI](https://github.com/horizon-rust/horizon/blob/main/docs/modding/src/tutorials/01-setup.md) in the `flow` directory and run `cargo horizon-mod build`, then `cargo horizon-mod check target/horizon-mod/flow.hmod`. The manifest pins the SDK. No engine checkout is required.

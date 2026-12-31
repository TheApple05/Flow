# A dam, boat and village in Horizon

[![Flow dam release video](preview.png)](https://github.com/TheApple05/Flow/releases/download/v0.1.0-alpha.2/Flow-dam.mp4)

[Watch the public download run](https://github.com/TheApple05/Flow/releases/download/v0.1.0-alpha.2/Flow-dam.mp4) · [Measurements](download.json)

All six original release assets matched their staged hashes. The downloaded `Flow.hmod` hash was `3fdaa609ebfe77f4a76041a89d56690446ff2de6da831d30b462252c714b319d`. In a fresh isolated instance the stock launcher selected its identical cached native build. The downloaded package repeated the dam test at 1280×720, render distance 7. After closure the reservoir held 3,758 units and the village held 730. A server query put the boat at x = 5.83. After the spring started, the total reached 4,548 with 60 supplied.

For the recording, hide the HUD, select realistic water and high quality, build with `--build-only`, then use `/tp @s 5.5 83 112.5` and `horizon-ctl look-at 0 67 100` with the same socket. Run again with `--open-only --record`. The video plays real sampled screenshots at twice the recorded speed, with labels added in the lower margin. The updated capture script is on the development branch.

## Original candidate

[Reproduction](../../tools/flow_dam.py) · [Water measurements](dam.json) · [Rain sample](weather.json) · [Source tested](https://github.com/TheApple05/Flow/commit/e3a81583c1bd2398f765edf2eb75d9109b130bc6)

The unmodified Windows launcher built the extracted alpha 2 mod on Horizon 26.4.1, SDK `66610a21ef0f07dd79a9c333f58d96a10c3b4186`. The camera used Vulkan, 960×540, four chunks, spectator mode and high-quality realistic water. This is an isolated player-built test scene.

| Gate closed | Flood after 160 game ticks |
| --- | --- |
| ![Closed gate with oak boat above it](closed.png) | ![Boat downstream of the open gate](flood-8.png) |

The gate held 4,488 units. Opening it released 676 into the village over 160 ticks. At that point 3,775 remained upstream and 37 occupied the gate. Closing the gate left 3,774 upstream and 714 downstream. Every snapshot conserved 4,488. The test compared non-water blocks outside the gate plane and found no change. The boat started at x = −7. A server entity query placed it at x = 5.74 downstream. This proves transport in the modded scene. It does not isolate how much the engine and the mod each contributed.

The protected spring brought the total to 4,524. After enabling rain and groundwater and starting rain, the total rose to 5,133 including nine measured units of precipitation. The groundwater reserve stayed empty in this sample.

![Rain falling across the closed dam](rain.png)

## Local styles

| Off | Smooth |
| --- | --- |
| ![Horizon surface](off.png) | ![Smooth overlay](smooth.png) |
| **Realistic** | **Voxel** |
| ![Realistic overlay with caustics](realistic.png) | ![Voxel shading](voxel.png) |

The pipeline was available at both 8 and 16 blocks. The overlay samples exposed water, with estimated bed color and animated caustics. Normal block geometry remains visible. These presets have yet to match the long swells, spray and optical detail of Symplect3D.

## Other live fixtures

- [Ocean, diversion and pressure test](living2.json) with [controller](../../tools/flow_living.py). A fixed ocean inlet accepted eight surplus units. After sealing the canal, all 22 downstream units stayed on that side and six reached a newly opened annex. A blocked spring retained its registration. Reopening it after a diversion left 64 on the left and delivered 53 to the right with the remainder in transit.
- [Pressure fountain](fountain.png). With no spring or drain, the submerged pipe lifted 16 of 80 units over a raised spillway into a separate collector.
- [Cross-chunk drop](drop2.json) with [controller](../../tools/flow_auto.py). In automatic mode the test opened a gate at x = 15. All nine observations contained 24 units. Eight reached the floor 19 blocks lower on the far side of x = 16.

The controllers require Python 3, a fresh isolated seed-42 creative Overworld with test terrain and a compatible `horizon-ctl` endpoint. Pass `--ctl PATH --socket ENDPOINT --disposable --out NEW_PATH`. The dam script needs a rendered session. Its output path is a directory. The other scripts take JSON file paths. The tests replace world blocks, camera and settings. Use a separate save for each. The dam in these captures was built with `--build-only` and later opened with `--open-only` from the same camera.

## Server, save and removal

The same package built a dedicated export. It opened an isolated copy of the 5,149-unit save on loopback. Forcing the four chunks containing the dam into memory produced 5,209 with 60 supplied, then 5,289 with 140 supplied. The oak boat remained at (5.74, 66, 100.11). Disabling Flow for two seconds returned control to the game. The first later active reading was 4,849 with 56 supplied, demonstrating that handing back control can change the water. The server then released the chunks, saved the world and shut down. There were no connected clients in this test.

A [separate restart](restored.json) showed the original 5,149 units plus 52 and then 72 from the saved spring. After [moving away](travel.json), two consecutive reads with missing chunks held at 5,365. Returning brought the volume to 5,417 with 268 total added. A third copy [loaded on stock Horizon without Flow](removed.json). The client warned about the missing mod and rejected the Flow command. Water was already changing under ordinary rules. Keep the original backup.

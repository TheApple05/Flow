# Cascade Cove in motion

**[Watch the cove · 33 seconds](https://github.com/TheApple05/Flow/releases/download/v0.2.0-alpha.1/Flow-Cascade-Cove.mp4)** · **[Watch the dam · 6 seconds](https://github.com/TheApple05/Flow/releases/download/v0.2.0-alpha.1/Flow-dam.mp4)** · [Play this world](../../../FLOW-SHOWCASE.md) · [Native session](../native/README.md) · [Performance](../timings/README.md)

![Lower waterfall from the downstream bank](curtain.png)

These silent clips show the [gameplay package](../recovery/launcher.json) on Windows, Horizon 26.4.1 nightly `66610a2`. The [world](../world.json), time of day, weather command, camera and light match within each pair. Horizon rendered every frame through its offscreen exporter at 1280 × 720 and a fixed 24 FPS. The [capture tool](../../../tools/flow_take.py) counted the exported frames and recorded the server state. The edit adds only labels, joins complete views and places the two dam views side by side. See [take records](takes.json). No FPS measurement uses this capture.

## Follow the waterfall

| Time | What to look for |
| --- | --- |
| 0–8 s | Look up at the same cliff in stock and Flow. The spring comes from Flow's saved supply. Stock opens the terrain with a bare cliff. This comparison includes the simulation. |
| 8–16 s | Look upstream from the pool. Trace the impact between the rocks and the whitewater flowing out. |
| 16–23 s | Look from the channel, first in Smooth and then in the geometry view. The unshaded second pass shows the surface and falling sheet. These are separate moments at the same location. |
| 23–26 s | Dive below the impact and watch the bubbles. |
| 26–30 s | Turn seaward for the incoming swell. |
| 30–33 s | Look up at the underside of the moving surface. |

The last view exposes blue blocks around submerged plants. Small wet areas can form flat patches on high ledges. The sheet still shows joins between sections, particularly near impact. The [plant repair](https://github.com/TheApple05/Flow/commit/f86858c2af4270b122593735e776efb1f992e25c) belongs to a later development build. Keep these views for its regression check.

## Open the dam

At the start, both cameras see a sealed reservoir with a 15-block gate, 4,488 eighths of a block of water upstream and no downstream water. The [two gates](../../../tools/flow_cove_sites.py) here are the same village site on separate copies. Both panels open after frame 24. At the end the stock water has reached 73 downstream cells, Flow 161. Flow has transferred 457 eighths into the downstream reach. The server counts 4,488 overall. After the take, closing the Flow gate leaves 471 downstream and still 4,488 overall. The [two-cycle test](../native/gates.json) separately checks the village and laboratory. The village uses the coarser regional simulation. Its water looks much flatter than the central pool.

## Listen from the deck

Horizon recorded its own 48 kHz stereo output in a separate run. The [level test](../../../tools/flow_sound.py) moves one listener, changes per-layer gain and places a removable stone wall. Music and other mixer categories were off, ambient at 1 and master at 0.00001 on this isolated test instance. [Numeric results](levels.json) cover roughly 2.3 seconds per position. The quiet control has zero signal.

| Change | Observation |
| --- | --- |
| Turn west to east | Channel energy balance changed from +0.9995 to −0.9995. Positive means louder on the right. The near-total separation warrants listening tests with headphones. |
| Place a four-block-thick wall, then remove it | RMS with the wall was 37.3% of the restored level (−8.6 dB). The test verified all 264 wall blocks and their removal. |
| Dive from the same horizontal position | First-difference energy divided by signal energy fell from 0.04588 to 0.00094. This measures the relative loss of fast changes in the signal. |
| Mute the waterfall, enable bubbles and move under the fall | RMS rose above the silent control to 1.77 × 10⁻⁷. |

The first planned wall intersected the bridge and rocks. We surveyed the site before placing any blocks and used a clear volume above the bed. An early command check also saw old chat feedback. The test now waits for each new volume acknowledgement. The successful sequence used the same disposable world after the interrupted attempts. These measurements leave listening quality, depth cues, cave reflections, surround output, other devices and locating a hidden stream by ear open.

### Listening for walls and roof materials on the development branch

In alpha.21 the six layers still use procedural sound. The [mixer](../../../flow/src/soundscape.rs) varies the spectrum and impact rate with flow, bed and cover. It samples the surface above the listener during rain, checks for local rain instead of snow and can hear a leaf canopy even when the closest visible water lies elsewhere. Use `/flowstyle volume rainfall 100` to isolate this layer after muting the other five.

- The source model draws on [Zheng and James, Harmonic Fluids](https://www.cs.cornell.edu/projects/HarmonicFluids/). The free-bubble estimate uses [Melville's 1 mm reference](https://airsea.ucsd.edu/wp-content/uploads/sites/10/2019/06/1996_Melville-ANNUAL_REVIEW_OF_FLUID_MECHANICS_vol_28.pdf#page=32) and a depth correction. These are synthesized resonances. The block timbres and distribution of sizes are artistic choices.
- The [Steam Audio geometry guide](https://valvesoftware.github.io/steam-audio/doc/unity/guide.html#tag-acoustic-geometry) describes the roles of obstruction and reflection. Flow uses the blocks Horizon already has. It samples one of five directions every three active client ticks, out to 12 blocks. The strongest candidate's extra path length controls a delayed copy. The summed strength sets its decay. The mod blends the two taps when a path changes. The return shares the source's position. Directional echoes, diffraction and long cavern tails remain open.
- Use a fresh copy for [the sound trial](../../../tools/flow_sound.py) with `--materials`. It repeats the tests above, then measures rainfall on planks, persistent cherry leaves and planks again under the same sky, followed by a muted control. Save all four measurements. Compare the fraction of fast changes and listen for the contrast at normal playback speed. The table above belongs to the earlier build.

## Two clients

The [LAN replay](lan.json) ran the gameplay package on both clients with a local integrated host. During two open/close cycles, both players measured the same downstream volume at every checkpoint, in eighths of a block. Village readings were 147, 165, 650 and 664. Laboratory counts were 58, 65, 162 and 163. Totals remained 4,488 and 800 eighths respectively. On rejoin the laboratory still held 800. The shore balanced at step 1,041. See [the separate dedicated-server restart](../recovery/README.md) and the [LAN harness](../../../tools/flow_loopback.py).

### Guest on an ordinary host

The [compatibility check](../../../tools/flow_client_only.py) used an unmodified stock game as a loopback host with no Flow server code, a fresh generated world without the showcase and a guest using only the client-side native mod. Smooth, Realistic, Voxel, Off and Smooth again all preserved the host's exact water block states. After the host opened the gate, both sides saw 128 water cells, 25 downstream. These are [ordinary Horizon water levels](visuals.json).

| Host | Guest |
| --- | --- |
| ![Stock view of reservoir through a barrier](stock.png) | ![Missing side faces with Flow Visuals active](visuals.png) |
| ![Guest with Flow rendering switched off](off.png) | ![Guest view of stock water after the gate opened](opening.png) |

**Known defect.** In this build the sides are missing when looking through the invisible barrier. Turning Flow rendering off restores the host's appearance. The [newer boundary code](https://github.com/TheApple05/Flow/commit/66fa5ef0d723de2d3b003e9f25ee47860e4fa7bf) needs the same in-game test. This local test leaves internet servers and other mod policies unverified.

## Extension test

The [example mods](../../../flow-examples/README.md) ran alongside the gameplay package in one native client. The [installed versions](extensions.json) include the same Flow source digest as the two-player test. Use a new copy of the Cove. Run [this procedure](../../../tools/flow_addons.py) as its operator.

* With writes disabled, Lockkeeper could read depth and composition. Both a pump and a ballast command were refused.
* After opt-in, Lockkeeper moved 256 units and displaced 0.84681 blocks of water at 65% occupancy. Estuary processed 40 steps and proposed 1,562 changes by the time writes were disabled again. Its counters then stopped and the pump was refused.
* Tideglass recorded 48 underwater samples after diving. The [sealed pool](addons.json) held 13,102,824 units at steps 195 and 308 with no budget error. The [standalone circuit](../recovery/README.md) uses Flow alone.

![The three examples reporting permission changes, displacement and a dive](addons.png)

This also shows two remaining visual defects in the first release. Bright lines outline the underside of the surface. Blue faces surround some submerged plants.

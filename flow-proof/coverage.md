# Acceptance checks for Flow

[Roadmap](../FLOW-ROADMAP.md) · [Requirements](../Flow.md) · [Release candidate](https://github.com/TheApple05/Flow/releases/tag/v0.1.0-alpha.3)

The tested packages run without the experimental fork. The release uses the public 26.4.1 native SDK. The server owns gameplay, block changes and source permissions. Ordinary Horizon block updates carry water to other players. Clients compute their own surface shading. Physics remains off until an operator selects a region or enables automatic simulation.

## Water model

| Requirement | Demonstrated | Remaining |
| --- | --- | --- |
| Finite volume, gates, pressure and displacement | [Solver](../flow/src/hydraulics.rs), [two-player gate](dedicated.md), [pressure fountain](dam/README.md), [reserve](alpha3/README.md) and [survival bucket](alpha3/published.json) | Arbitrary waterlogged shapes and recovery when a sealed regional volume has no space |
| Ocean exchange and inland isolation | [Registered ocean columns](../flow/src/coast.rs), [canal closure on a real coast](alpha3/sea-active.json) and [fixed-boundary outflow](dam/living2.json) | Automatic discovery and detecting a disconnected bay after terrain edits |
| Existing streams, springs and falls | Ordinary water is left under stock control by default. Protected springs, blocked outlets, diversion and resumed supply work in [selected volumes](dam/README.md) | An existing water state alone cannot identify the builder’s intent. A natural river or fountain can stop in automatic mode. An old-save preview, source map and proven migration remain open. Keep automatic simulation off on valuable saves |
| Rain, snow, groundwater and temperature | [Cycle](../flow/src/cycle.rs), [freeze logic](../flow/src/frost.rs) and [in-game recharge and ice](alpha3/seasons4.json) | End-to-end snowmelt, evaporation and extended seasonal balance |
| Large worlds | [Cross-chunk drop](dam/drop2.json), [sparse active tiles](../flow/src/catchment.rs), [restart and travel](dedicated.md) | Long rivers, sustained floods, storms, very large oceans and recovery after queue saturation. An unloaded edge can need another event |
| Builds and damage | [No changed village solids](dedicated.json), [underwater blast](alpha3/published.json). Flow has no erosion feature | Deliberate explosions still follow normal game rules. Erosion and current damage stay on the future roadmap |

## Gameplay and rendering

| Requirement | Evidence | Remaining |
| --- | --- | --- |
| Boat, item and player forces | [Boat through the dam](alpha3/README.md), [feather and iron](alpha3/published.json), [force options](../flow/src/forces.rs) | Full tilt and inversion need engine support. Steering under load, player wakes, undertow, drowning, rider ejection and underwater knockback need live tests |
| Waves and whitewater | [Impact tests](alpha3/published.json), [server surge](../flow/src/surge.rs), [local surface](../flow/src/surface.rs) | Large breaking waves, tsunamis, realistic entrainment, spray returning to water and stable distant transitions |
| Three selectable styles, individual effects and weather | [Shoreline, storm, underwater views](alpha3/README.md), [controls](../FLOW-GUIDE.md) | The presets share the same physics. Full refraction, reflected geometry, realistic sediment transport and matched reference motion are open |
| Client-only mode | [Separate visual distribution](../tools/flow_visuals.py) joined an unmodified Horizon server | Other server implementations, custom packs and compatibility with other mods |
| Multiplayer | [Two real clients on a dedicated server](dedicated.md) exercised both gates, travel, rejoin and server restart on alpha 2. Alpha 3 [reopened the dam](alpha3/README.md) and passed integrated gameplay | Repeat the entire two-player sequence on alpha 3, test latency, crowded scenes and bandwidth |
| Installation and removal | [Two downloaded packages on fresh Windows instances](alpha3/README.md), dedicated export, copy of a save loaded without Flow | Install on additional operating systems, lower hardware tiers and an environment without a warm launcher cache |

## Why the current limits matter

* The [native movement hook](https://github.com/horizon-rust/horizon/blob/66610a21ef0f07dd79a9c333f58d96a10c3b4186/crates/horizon-client/src/game/modding/native_entity_moves.rs#L670-L718) handles yaw and pitch for specific entity targets. It has no boat branch or roll argument. Impulses move the hull. Optional passenger ejection cannot invert it. A supported boat pose and synchronization path is still needed.
* The [pipeline](https://github.com/horizon-rust/horizon/blob/66610a21ef0f07dd79a9c333f58d96a10c3b4186/docs/modding/src/how-to/client/render-pipelines.md) fixes vertex processing and bindings. The [current shader](../flow/assets/flow/shaders/pipeline/surface.wgsl) estimates the sky, glints and bed lighting. It cannot trace reflected or refracted rays through the rendered scene with the inputs it uses.
* The [Windows benchmark](uncapped.md#published-alpha-3) found a substantial gap even with an empty mod. The supported native launcher compiles the mod against a separate prebuilt runtime. Changing that runtime’s allocator and compilation profile requires engine work. The zero-loss target remains unmet. Production qualification also requires frame-time, server tick, memory and traffic results on representative worlds and hardware.

## Visual and numerical references

[Symplect3D’s rock pool](https://github.com/tuzuminami/symplect3d/blob/main/examples/rock_pool.rs) uses a prescribed wave and a separate whitewater pass. [Open sea](https://github.com/tuzuminami/symplect3d/blob/main/examples/open_sea.rs) drops unresolved frequency layers with distance. [Clear water](https://github.com/tuzuminami/symplect3d/blob/main/examples/clear_water.rs) follows reflected and transmitted rays. These guide the visual target, especially wet edges, foam lifetime and moving light on sand. The captured shore still shows ordinary block water through a subtle overlay.

[Intertidal](https://github.com/jeantimex/Intertidal) demonstrates adaptive particle-grid liquid and whitewater on WebGPU. Its visual simulation requires compute and surface reconstruction. Flow needs a server without a GPU, finite Minecraft water levels, and persistent world edits. It uses a bounded CPU solver in eighths of a block with a separate local wave field. That avoids a GPU requirement for the authoritative simulation but limits resolution. No third-party fluid engine, game assets or sample footage are bundled. A head-to-head motion and runtime comparison with those reference implementations remains outstanding.

# Flow

**Water physics for [Horizon](https://github.com/horizon-rust/horizon)** · [Development roadmap](FLOW-ROADMAP.md) · [Try the alpha](https://github.com/TheApple05/Flow/blob/flow/FLOW-GUIDE.md) · [Public project](https://github.com/TheApple05/Flow)

Stand behind a waterfall and listen to it hit the rocks. Step through the curtain. The current carries a trail of foam out to sea until an incoming wave folds it back into the pool. A sheet of water runs off the stone beside you. The dark line it leaves tells you how high the last wave reached.

That is the standard for **Flow**. A player should be able to tell where water came from, what is moving it and what just happened there. Give each body of water character through its shape, motion, light, sound and history. Aim for the realism of leading real-time simulations, especially [Symplect3D](https://github.com/tuzuminami/symplect3d), in a world players can still change one block at a time.

> **This is the target specification.** [Cascade Cove 0.2.0-alpha.50](https://github.com/TheApple05/Flow/releases/tag/v0.2.0-alpha.50) is an experimental standalone mod for stock Horizon. Its most detailed simulation covers the central shore. Ordinary worlds use selected regions and can lose existing flows when converted. Use a disposable copy. [Watch the current water](https://github.com/TheApple05/Flow/releases/download/v0.2.0-alpha.50/Flow-Cascade-Cove.mp4) and [check the evidence](FLOW-ROADMAP.md#current-evidence) for what is still open.

[Two defining scenes](#two-defining-scenes) · [Water model](#water-model) · [Living environments](#living-environments) · [Light and sound](#light-and-sound) · [Gameplay](#gameplay) · [Controls and scale](#controls-and-scale) · [Showcase](#showcase) · [Development and delivery](#development-and-delivery)

## Two defining scenes

**Cascade Cove tests the character of the water.** Follow a mountain river over a cliff to a rocky coast. Freshwater meets the sea. You can see the collision from the ridge, feel it in a boat, hear it through the forest and swim underneath it. Move one rock. The stream must split differently, its impact must move and the old foam must keep travelling. Use ordinary Minecraft blocks, default textures and normal lighting, with no external shaders.

**The Dam tests multiplayer physics and persistence.** Open a gate above a village. The reservoir falls. Water accelerates through the gap, turns a boat and spreads around intact buildings. A second player sees and can change the same flood. Close the gate. The water settles at new levels. Leave until the chunks unload, restart and return. Account for the water on both sides, including continuing inflow. The upstream spring still feeds its waterfall.

**The Hydraulics Laboratory tests the numbers.** Measure water entering, leaving and changing form under controlled conditions. Use those results to explain what players see in the cove and the village.

### Defaults and ownership

| Decision | Starting behavior |
| --- | --- |
| World rules | **Balanced** on worlds choosing Flow physics. Preview existing builds and supplies before converting a save. The world owner controls gameplay. |
| Client presentation | **Smooth** with Minecraft colors and **Auto** quality. Body and environmental interactions are visible by default. Each player controls appearance, sound and camera effects. |
| Water supply | Effectively infinite open oceans, finite inland water and individually protected feeds for existing flows. Ordinary bucket water is finite under these rules. |
| Risk | Physically caused disturbances are active. Spontaneous disasters are off. Survival consequences have separate switches. Water-driven erosion and block damage are outside the initial release. |
| Compatibility | A master switch restores ordinary Horizon behavior. Unsupported servers retain their water and movement rules. The showcase, external packs and extra machinery are optional. |
| Performance | Target every device that runs Horizon and zero measurable loss in FPS, frame times or server tick performance. Report results by device and workload. |

The [roadmap](FLOW-ROADMAP.md#delivery-plan) pairs each of the 41 decisions with an acceptance check. Both documents use the same decision numbers and group them by topic. The original requirements for conservation, world safety, multiplayer, performance and standalone delivery apply across all of them.

## Water model

### 01 Continuous surfaces and breaking water

Use an adaptive hybrid. Represent ordinary pools, rivers and swells with continuous surfaces. Resolve real three-dimensional flow locally wherever an overturning crest, collision, confined jet, falling sheet or splash needs it. Water can wrap around an obstacle, leave the surface, break into droplets, cross air and rejoin another body. Change representations seamlessly in both directions, preserving volume and motion. With optical effects off, a player must still see the wave curl, the sheet separate and the water respond to a changed bank.

### 02 Volume, motion and composition

Track independent properties so a single parcel can be cold, salty, turbulent and full of bubbles at once. Preserve evolving conditions across mixing, settling, saves and simulation boundaries.

| What changes | Required range and transitions |
| --- | --- |
| Amount | Hundreds to thousands of distinguishable levels per block or equivalent continuous precision. Resolve a film, a partly filled corner and the displacement of a small object well below one eighth of a block. |
| Motion | Still, flowing, pressurized, turbulent, rippling, rolling, breaking and falling water. Resolve overlapping currents and waves. |
| Entrained air and airborne water | Aerated whitewater, foam, bubbles, spray, individual drops and mist form, travel, merge, dissipate or fall back. |
| Composition | Fresh, brackish and salt water. Track minerals, dissolved material, organic matter, suspended sediment, mud, pollution, stagnation and algae. |
| Temperature and phase | Snow and snowmelt, slush, freezing water, ice, thaw, evaporation, vapor, steam and condensation. Transfer the corresponding water between stores. |

A flood can pick up loose sediment, turn brown, whiten over rapids and gradually clear in a quiet basin. Suspended sediment can move and settle without removing terrain blocks.

### Water balance and pressure

- **Set the boundary.** Open ocean can supply and receive water. Opening a canal connects it to that boundary. Sealing it leaves the trapped water finite. Recheck connectivity after edits, including bays cut off from the sea. A biome or remembered coordinate alone cannot establish an ocean connection.
- **Account for every transfer.** Lakes, ponds, streams, reservoirs, caves, fountains, placed pools and buckets spend their stored water and explicit inflow. For each test area, ending storage equals starting storage plus inputs minus outputs. Count coastal exchange in both directions, rain, protected supply, evaporation, drainage, transfers by players and flow across the boundary. Track groundwater, ice, airborne water, containers, water in transit and displaced water awaiting space exactly once. Separate decorative particles from simulated mass.
- **Respect pressure.** Connected open basins at different heights equalize through a submerged gate when conditions allow. Elevation, confinement, depth and the shape of an opening affect pressure and discharge. A tower must feed an underground passage and lift a fountain until the available head falls. A sealed cave can flood through an opening.
- **Displace water with every edit.** Placing a single block raises or redirects water. Removing one opens capacity. A sand slide can launch a large wave and a TNT crater can fill. A full sealed volume must retain displaced water safely until space opens. Save pending transfers. Limits on displacement response, sensitivity or wave height must conserve water.

### 09 Water smaller than a block

Refine horizontally and vertically where needed. Resolve corners, thin sheets, individual drops, narrow rivulets and waterlogged cavities. Raindrops merge into puddles that spread, join, soak in or evaporate. Trickles run down walls. Drops cling to overhangs and fall from cave ceilings. Let nearby interactions gain detail without dividing every quiet ocean block into a fine grid.

### 22 Contact with Minecraft blocks

Follow the actual solid and open parts of fences, slabs, stairs, doors, trapdoors and other partial shapes. Keep square edges, collision geometry and player builds intact. Surface tension curves the meniscus up a wall and holds droplets at sharp edges. Water beads on glass, streaks down windows, soaks into soil, spreads over stone and trickles through plants. Wet surfaces darken, reflect more light and retain streaks and beads. Dry gradually from the last contact line, including footprints and the reach of retreating surf.

### 11 Protect the supply of existing flows

**Existing streams, rivers, mountain springs, underground flows, waterfalls, fountains and player-built water features must keep running by default.** Treat a water source, the route it takes and the pool it fills as distinct things.

1. Before enabling advanced physics on an old save, map likely feeds, outlets, ocean connections, builds and finite pools. Preview affected farms, generators, elevators, redstone and decorative features. Explain ambiguous cases, preserve them safely pending review and let the owner correct the map. Test on copies with a recovery path.
2. Combine persistent sources with aquifers, rain, snowmelt and groundwater. Estimate the discharge needed to sustain each feature, vary it with conditions and keep a protected minimum during drought. Expose each source, its rate and protection to the owner for adjustment or removal. Count every addition.
3. Let a dam back water up or divert it. Removing the obstruction releases what accumulated. Rerouted falls move with the outlet. A genuinely drained, isolated pool stays drained. Never repaint the old route or turn every old water block into an infinite source.
4. Keep protection, depletion, rerouting and actual levels through travel, unload, save, restart and multiplayer rejoin. Verify naturally generated and player-made examples separately.

### 29 Water beyond loaded chunks

Run detailed physics around active players and interactions. Track distant connected waterways with inexpensive estimates of volume, discharge, pressure, storage and travel time. Apply bounded elapsed-time calculations for intervals that have not already been simulated. Keep a common clock and account for each crossing once, even when two players approach from different ends.

A dam can fill while everyone is thousands of blocks away. A breach reaches downstream settlements after a delay. Distant lakes respond to rainfall and evaporation, groundwater recharges and falls retain their feeds. Reconcile local detail smoothly when players return days later. Avoid forcing chunks to load, replaying days of work in one tick, counting inflows twice, stalling queues or changing levels abruptly.

## Living environments

### 05 A place has a history

Players should recognize a body of water by watching it move, even when its color is hidden. Geography, climate, season, depth, exposure, nearby materials, living things and recent events all matter. Two neighboring rivers can behave differently. Subtle movement needs a cause. An undisturbed, sheltered pool can become completely still.

| Place | What gives it away |
| --- | --- |
| Forest creek and spring | Clear shallows, fine ripples crossing at stones, leaves caught in small eddies and moving light on gravel. |
| Pond and mountain lake | Quiet margins, a cold mirror broken by a passing gust, deep glacial turquoise where minerals scatter light. |
| Swamp | Slow green water, suspended matter, algae collecting in still patches and occasional rising bubbles. |
| River | Pressure against boulders, rolling rapids, sheltered banks and a muddy tributary tracing its path through clear water. |
| Open sea | Long overlapping swells, distant whitecaps and a visible change of rhythm as waves enter shallows. |
| Waterfall | A sheet stretches, divides, strikes a pool and sends a circulating current and a trail of foam downstream. |

### 10 Weather and the water cycle

Rain dimples water, wets leaves and roofs, runs off eaves, follows slopes, fills depressions and joins streams. Soil types absorb at different rates. Saturation changes runoff, replenishes groundwater and produces seepage. Aquifers feed caves and springs. Snow stores water until melt feeds mountain streams. Evaporation, freezing, thaw and dry periods alter reserves and lake levels.

Heavy rain can create temporary falls, overflowing rivers and flash floods in narrow valleys. On the coast, wind drives waves, spray and surge. Dry spells reduce small unprotected supplies. Expose per-world controls for weather intensity, rainfall, snowmelt, absorption, replenishment, groundwater, evaporation and freezing. Give **flooding and drought independent switches**. Preserve protected minimum flows and account for any curtailed input or redirected overflow.

### 08 The moving shoreline

Underwater terrain changes wave speed and shape. Follow a swell as it bends around an island, steepens, curls, breaks on a submerged rock and drives a thin sheet up a beach. Let water rush through gaps, leave small tidal pools, drain from shelves and collide with the next incoming wave. Foam lingers and retreats. A cliff throws spray upward. Behind the same cliff a sheltered bay stays calmer. Recompute the pattern when a player changes the beach or opens a channel.

### 12 Waterfalls

Use discharge, fall height, lip shape, obstacles, gravity and wind to determine the form of each fall. Trickles cling to rock. Narrow streams separate into drops. Powerful curtains accelerate, stretch and narrow, divide around ledges and blow sideways. At impact, produce turbulence, a circulating plunge pool, undertow, foam, entrained bubbles, saturated rock, airborne spray and drifting mist. Dense sunlit spray can produce a rainbow. Change the sound with height, volume, surroundings and what the water hits.

### 17 Waves, surges and extreme events

Small disturbances, everyday waves, long swells and extreme events share physical causes. Resolve constructive and destructive interference, standing waves, tides and tidal currents, rogue waves, whirlpools and strong undertows. High winds can turn an exposed ocean violent. A falling mass, landslide, underwater TNT or sudden terrain displacement can launch waves proportional to the impulse. Underwater blasts also send out pressure fronts.

Scale dam failures, flash floods, storm surges, displacement waves and tsunamis to the event and terrain. Narrow valleys can amplify the flood. Seabed shape affects arrival, run-up and whether water draws back first. Floods can carry swimmers, mobs, boats and dropped items. Operators can generate and control events, tune sensitivity, intensity, maximum height and natural frequency. Keep spontaneous disasters off by default and physically triggered responses on. Water alone leaves structures intact.

### 19 Life and small disturbances

Leaves, petals, twigs and pollen drift, snag and collect in eddies. Falling debris, passing objects and insects leave temporary ripples. Bubbles rise from the bed. Wind roughens patches of the surface. Aquatic plants and seaweed bend with the current and affect local flow. Fish leave wakes, stir sediment and react as schools to disturbances. Stagnation encourages algae. Where the ecology supports it, disturbed bioluminescent organisms glow. Leaves drip after rain and wet footprints fade. Set densities by biome and allow manual and adaptive detail controls. Preserve gameplay effects at every graphics level.

## Light and sound

### 03 Three views of the same water

| Style | Visual intent |
| --- | --- |
| **Smooth** · default | Continuous, physically convincing water with Minecraft's biome colors, lighting, atmosphere and surrounding block textures. |
| **Realistic** | Pursue near-photographic Symplect3D water, from the thinnest backlit crest to the dark sea beyond it. Respect the world's light, materials and resource pack. |
| **Voxel** | Express the same levels, currents and wave shapes in a deliberately blocky style. Keep the movement, depth and contacts legible. |

Switch styles from graphics settings without changing volume, collision, hazards, buoyancy or server state. Every style must work with the default resource pack.

### 04 Replace the water surface

The [alpha shoreline](https://github.com/TheApple05/Flow/blob/flow/flow-proof/alpha3/sea-realistic.png) shows the problem. The repeating blue texture and flat surface still dominate. When Flow rendering is active, fully replace the standard water surface, including falling faces and the underwater view. Draw one coherent boundary between water, air and terrain. Retire the underlying tiled water texture and overlay. Preserve the ordinary Horizon rendering path when Flow is disabled.

### 06 Procedural detail

Build the appearance from fluid geometry, surface orientation, light transport, material properties and motion. Add overlapping micro-ripples, tension at edges, foam filaments, individual bubbles, suspended particles, wind streaks and changing roughness. Inspect one block from directly above as well as an entire coastline. Details travel with the water, respond to shelter and fade as their cause subsides. Avoid obvious tiling, looping, sliding patterns and perpetual noise.

### 07 Color that travels with the water

Combine wavelength-dependent absorption and scattering with light path length, sky, bed material, shadows and biome influence. Carry salinity, minerals, sediment, algae, organic matter and dissolved substances with the flow. A mountain stream can be nearly colorless, a glacial lake turquoise, a rain-swollen river brown and an ocean aquamarine grading to nearly black blue. A silty tributary forms a plume that stretches, mixes and settles. Show fresh and salt water meeting through their actual optical differences and suspended matter.

### 23 Clarity and transmission

Use the distance light travels in water, its composition, temperature, pollution, turbulence and aeration. Looking down reveals the bed through clear shallows. Looking across the same patch strengthens Fresnel reflections. Waves distort both views. Depth progressively absorbs light. Distinguish the boundary of a muddy plume, the lens of a single drop, a translucent waterfall curtain, the glowing thin edge and sunlit interior of a curling wave, and opaque whitewater dense with bubbles.

### 13 Light throughout the day

Reflect sky, clouds, sun, moon, stars, terrain, trees, buildings, entities and local light from torches and lava. Motion bends reflections and refracted views. Calm water sharpens toward a mirror. Cast moving tree shadows onto shallow gravel. Focus refracted light into shifting caustics, let passing waves reshape underwater shafts and make ripples glint and drops refract sunlight. Stretch golden sunsets across swells, shimmer under moonlight and briefly illuminate water and spray with lightning. Local bioluminescence follows real disturbances.

### 24 Whitewater from impact to stillness

1. Breaking crests, impacts, shear and rapid velocity changes entrain air. Show thick aerated water below a fall and bubbles trapped under a breaker.
2. Give submerged bubbles different sizes, lifetimes and buoyancy. Let them rise, merge, burst and feed surface foam.
3. Carry foam with currents and wind. Stretch it into fine lace, collect it along rocks, hulls, floating debris and eddies, wash it onto beaches and let it decay. Foam already released continues downstream after a gate shuts.
4. Tear spray from crests and impacts. Drops follow gravity and wind, hit solids or rejoin the surface with secondary ripples. Fine spray becomes drifting mist according to height, discharge and wind. Keep the water balance intact as visual detail changes.

### 25 Water and air

Tie local humidity, evaporation, condensation and mist to water activity, temperature and shelter. Morning fog gathers over lakes and lifts as the day warms. Gusts push spray inland through trees, move foam and draw directional ripples across exposed water. Warm water steams in cold air and at lava contact. Condensation forms on cold cave ceilings. Frost and icicles grow around freezing falls. Light passing through droplets creates shafts, soft halos, illuminated mist and rainbows that move with the viewer.

### 18 Atmosphere changes with conditions

Favor clear turquoise shallows, gentle ripples, rich caustics and misty dawns in peaceful play. Let wet banks, imperfections, debris and sediment keep even a beautiful scene grounded. Shift continuously into dark swells, heavy whitewater, dense spray and violent storm light as conditions change. The same lake must carry sunrise, noon, sunset, moonlight and a thunderstorm without a preset change.

### 14 Crossing the surface

Draw the moving waterline across the camera, including simultaneous above-water and underwater views. From below, see the underside of waves bend the sky and light. Carry drifting particles, swimming bubbles, air escaping submerged structures and clouds kicked up from muddy beds. Allow clear flooded caves with trapped air and increasingly dark deep ocean. Link depth to pressure, current to movement and submerged volume to displacement. Sound becomes directional and muffled underwater. On surfacing, optional droplets run down the view. Keep camera effects, visibility, audio and gameplay consequences independently adjustable.

### 26 Sound as a way to navigate

Players should be able to find a hidden creek or hear a large fall through the trees before seeing it. Start with a low distant roar. Reveal separate streams, impacts, bubbles and spray as the listener approaches. Vary sound with velocity, discharge, turbulence, impact force, depth, material, distance and direction. Reflect sound off cliffs, echo in caves, muffle it behind walls and change propagation underwater.

Distinguish a trickle from a river, surf on stone from water washing over sand, backwash over gravel, rain on leaves and roofs, individual drips, bursting bubbles, boat slosh and the deep pressure of a submerged explosion. Avoid obvious repeating loops. Provide independent category volumes and scale the number and complexity of sources on weaker hardware while retaining direction and timing.

## Gameplay

### 15 Players, mobs and items

Walking parts water around legs. Individual footsteps create overlapping ripples and splashes. Swimming strokes push water backward, leaving a wake and bubbles. Body shape and submerged volume set displacement. Jumping into a pool raises its level. Size, mass, carried load, dive height, velocity and momentum affect impact. A large mob entering a pool raises the level more than a small one. A higher dive makes a bigger splash and a deeper bubble trail. On exit, water cascades from the body, wets clothing and armor, then drips from equipment.

Let currents push swimmers, waves lift and carry entities ashore, and differences in density make items rise or sink. Expose independent world controls for currents, buoyancy, floating, sinking, drag, equipment weight, undertow, additional drowning risk in violent water, depth pressure and underwater blast force. Keep visible interaction enabled by default. Players can see a wake even when the owner disables demanding survival effects.

### 16 Boats and larger vessels

Sample support across the hull so bow, stern and sides respond independently. Resolve heave, pitch, roll, tilt and turning under load. Consider hull shape, draft, speed, acceleration, steering, passenger and cargo mass. Boarding rocks the boat. A loaded hull sits lower. Entry displaces water, paddles disturb it on each stroke and the bow drives a wave. Leave a turbulent wake, splashes, spray and foam.

Waves can wash over the gunwales and accumulate inside. Boats can surf crests, spin in currents and be drawn toward a whirlpool. Make rocking, capsizing, flooding and sinking independently controllable. An inverted buoyant hull remains recoverable. Demonstrate actual hull inversion, passenger behavior, synchronization and recovery. Expose the same buoyancy model to large modded ships.

### 30 World modes

| Mode | Rules selected by the world owner |
| --- | --- |
| **Visual Only** | Full local presentation over ordinary Minecraft water and movement. Respect the server's actual water levels and events. |
| **Vanilla Enhanced** | Add physical surface reactions and wakes while preserving traditional water mechanics and builds. |
| **Balanced** · default | Finite inland physics and protected flows with configurable compatibility exceptions for existing builds. |
| **Realistic** | Apply finite supplies, pressure, drainage, displacement and hydrology throughout the world, with explicit feeds and open ocean boundaries. |
| **Simulation** | Pursue maximum physical accuracy, including advanced environmental and survival consequences. Keep separate safety controls available. |
| **Custom** | Select individual rules, source behavior, compatibility exceptions and consequences. |

Offer explicit compatibility choices for infinite water generators, farms, water elevators, redstone contraptions and decorative builds. Account for water created by an enabled exception. Show the consequences before changing mode. The master switch hands control back to Horizon. It cannot undo a flood or restore an older save. Provide guidance and a tested backup and recovery path.

### 31 Building and controlling water

- **Ordinary blocks and tools.** Transfer precise, partial amounts with buckets. Fill cauldrons in rain, give sponges finite capacity and redirect water with doors, trapdoors and pistons. Use real openings, channels, reservoirs, canals, floodgates, underground conduits, water towers, pressure-fed fountains, drains and irrigation made from vanilla materials.
- **Creative and operator tools.** Provide placement and removal brushes, controllable springs, rivers and waterfalls, custom ocean boundaries and protected regions. Let authorized users inspect levels, pressure, velocity and direction, change feeds and trigger or tune extreme events. Support commands alongside the interface.
- **Optional engineering.** Provide dedicated sluices, valves, pumps, pipes, current-powered water wheels, machinery, drainage and irrigation equipment. Connect level sensors and pressure and flow detectors to redstone-controlled pumps, valves and floodgates for automatic reservoir management. These specialized blocks belong to the future Engineering module. Core hydraulics must work without them.

### Multiplayer and persistence

Develop single-player, LAN and dedicated multiplayer together. On compatible worlds the server owns volume, pressure, flow, hazards, source permissions, edits and forces. Use prediction and bounded correction where they improve responsiveness. Keep authoritative state independent of graphics presets, local visibility and cosmetic particle counts.

Two players must be able to operate the same gate, approach a flood from opposite ends or work far apart. Test latency, late joins, reconnects, chunk boundaries, travel, server restarts and many simultaneous interactions. Compare independent client observations at matching simulation times with the server's water balance. Version saved data and protect it through upgrades.

On vanilla and other unsupported servers, offer only compatible local effects. Never invent gameplay floods, alter movement or bypass server policy. Keep a separate client-only distribution where the loader requires it. Document package selection and incompatibilities with every release.

## Controls and scale

### 27 Graphics and performance

Graphics quality, visual style and gameplay mode are independent. A client on Potato and a client on Cinematic share the same flood, hazards and boat trajectory.

| Graphics preset | Intended use |
| --- | --- |
| **Auto** · default | Follow CPU, GPU, available memory and frame budget. Change detail smoothly as load changes. |
| **Potato** | Minimum hardware that runs Horizon. Retain distinctive flow, waves, depth cues, contacts, sound and readable whitewater. |
| **Low** | Integrated graphics and older computers. Use cheaper lighting, surface and particle approximations. |
| **Balanced** | Everyday play with nearby interaction detail and stable distant motion. |
| **High** | Powerful hardware with finer geometry, optical detail, spray and atmosphere. |
| **Cinematic** | Explicit preference for maximum visual fidelity approaching Symplect3D, even at a frame-rate cost. Report that cost separately. |

Allow manual overrides for individual effects, detail and simulation distances, resolution, particle and debris density, reflections, volumetrics, audio complexity, memory budget and target FPS. Distinguish local presentation distance from owner-controlled simulation policy. Scale cosmetic work smoothly. Preserve authoritative responses and all required events on a headless server or a machine without a discrete GPU.

### 28 From a rock pool to the horizon

Use supported interfaces for Horizon's current and future levels of detail (LOD). Gradually simplify geometry and unresolved wave detail while retaining connected surfaces, silhouettes, currents, reflections, scattering, weather and motion. A mountaintop view must still show ocean swells, storm fronts, distant waterfall mist and connected rivers. Fly from the pool to altitude and back without visible seams, abrupt level changes, disappearing flows or distracting popping at simulation, chunk or rendering boundaries.

### 32 Settings, diagnostics and sharing

Open Flow from Horizon's settings. A player can pick a style, see it in motion and reset it without editing files or learning commands. Make presets importable, exportable and shareable. Enforce permissions on the server, including for imported settings, operator commands and edits.

| Panel | Controls and feedback |
| --- | --- |
| Basics and live preview | Style, quality, sound and effect toggles. Show changes immediately in an interactive scene with waves, foam, transparency and reflections. |
| Appearance | Biome tint, depth color, transparency, reflection, refraction, ripples, underwater light and visibility, caustics, sediment, muddiness, algae, storm effects, foam, bubbles, spray, mist, wetness and camera droplets. |
| World physics | Mode, sources, simulation distance, gravity response, viscosity, surface tension, displacement sensitivity and limits, wave height and intensity, weather, evaporation, replenishment, freezing and individual gameplay consequences. |
| World inspection | Velocity and direction, level, depth, pressure, temperature, composition, active regions, aquifers, sources, protected areas, drainage paths and water balance. |
| Performance | Live graphs of frame and tick time, simulation work, memory, active detail and network activity. |

### 33 Interface design

Use Horizon's navigation, typography and components for normal settings. Give visual adjustments a moving preview and immediate slider feedback. Offer an expandable simulation editor with collapsible panels, graphical controls, live statistics and interactive graphs. Keep in-world overlays minimal and optional. Tie the views together through restrained water-inspired color, icons and animation. A first-time player should be able to enjoy Flow without opening the editor.

## Showcase

### 20 Where freshwater meets surf

The primary visual benchmark is **a rocky coastline at the foot of a mountain waterfall**. Stand at water level where the outgoing freshwater current meets incoming swells. A crest curls over a submerged rock. Its sunlit lip breaks into spray. Thick whitewater stretches into individual trails as fresh and salt water mix. Backwash spills between rocks into clear tidal pools. Look through the shallows to see the shifting light on the bed. Turn toward the trees to follow the mist inland.

### 21 The landscape

Build a temperate coastal rainforest from naturally generated Minecraft terrain, carefully enhanced with vanilla blocks. Use dense green forest, mossy wet rocks, sharp cliffs and blue-green water. Sun filters through the canopy and spray. Judge the result with the default resource pack, ordinary world lighting and no external shader installed. Keep Minecraft terrain visibly cubic.

### 39 Cascade Cove

Start with mountains approximately **150–250 blocks above sea level**. A lake feeds a winding river through a valley of springs, rapids, shallow pools, cascades and side falls. The central waterfall drops **more than 100 blocks** to the rocky inlet. Give the fall room to spread, split, meet the sea and throw mist into the forest.

The cove is partly sheltered and opens onto a broad ocean. Include submerged outcrops, exposed stone shelves, miniature islands, natural sandy beaches, turquoise tidal pools, underwater formations and aquatic vegetation leading to deep blue water. Hide accessible caves behind the falls. Provide views from ridge, riverbank, lip, pool, beach, boat and underwater. Leave inviting places to explore, build a home and alter the flow.

### 38 One connected world

Develop the other sites progressively in the same world. Connect them through mountains, rivers, underground waterways and coastlines wherever possible. Each location gets repeatable camera positions and paths, time, weather, initial water state, player actions, a visual comparison and a performance run.

| Location | What a player can test |
| --- | --- |
| **Cascade Cove** | Waterfall, rocky surf, mixing, tidal pools, shelter, coast and forest in one scene. |
| **Whispering Creek** | Shallow flow around rocks, dappled gravel, small wakes, floating leaves and forest runoff. |
| **Mirror Lake** | Reflections, true stillness, clarity, morning fog and a storm arriving over a lakeside village. |
| **The Abyss** | Open ocean, deep light loss, underwater pressure, currents and the moving waterline. |
| **Stormbreaker Coast** | Exposed surf, rogue waves, extreme weather, surge and coastal flooding. |
| **Crystal Caverns** | Underground rivers, trapped air, drips, condensation, echoes, aquifers and springs. |
| **The Dam** | Reservoir drawdown, gates, boat forces, a village flood, intact buildings and two-player persistence. |
| **Hydraulics Laboratory** | Controlled volume, pressure, material, displacement, synchronization and performance experiments. |

Also test a tropical lagoon's turquoise clarity, refracted light, soft foam and gentle waves as a comparison case. Keep the temperate rainforest as the defining landscape.

### 40 A separate public download

Offer the world and a dedicated showcase menu alongside Flow. All five choices work in Horizon. Keep normal compatible worlds fully usable without the showcase.

| Menu choice | Experience |
| --- | --- |
| **Explore** | Spawn and wander freely, swim, build and discover hidden routes without a required tour. |
| **Cinematic** | Run a real-time in-engine camera journey from lake to falls, through rainforest and beneath the ocean. |
| **Experiment** | Trigger storms and waves, open the dam and adjust water properties with intuitive controls. |
| **Benchmark** | Replay defined scenes and compare performance, physical accuracy and visual quality. |
| **Developer** | Inspect water balance, simulation detail, rendering cost and multiplayer synchronization. |

## Development and delivery

### 37 Build the physics and the experience together

Work through the [five milestones](FLOW-ROADMAP.md#delivery-plan) as one development effort. Own research, implementation, tests, optimization, packaging and public verification through delivery. Start with a small, playable section of Cascade Cove and the existing basin test. Evaluate the water model, geometry, lighting, whitewater, atmosphere, sound, player response and cost together there before expanding to world scale.

Use [Symplect3D](https://github.com/tuzuminami/symplect3d) as the primary visual reference. Study [rock pool](https://github.com/tuzuminami/symplect3d/blob/main/examples/rock_pool.rs) for shoreline motion and whitewater, [open sea](https://github.com/tuzuminami/symplect3d/blob/main/examples/open_sea.rs) for overlapping swells and distance, and [clear water](https://github.com/tuzuminami/symplect3d/blob/main/examples/clear_water.rs) for reflection, transmission and moving bed light. The reference rock pool prescribes its wave and simulates whitewater separately. In Flow, changing the terrain during play must change the pressure, current, next wave and spray. Compare real motion side by side, including the approach to a blocky shore.

Use [Intertidal](https://github.com/jeantimex/Intertidal) to compare adaptive particle and grid methods (PIC/APIC) with direct particle interactions (SPH) for breaking surf and whitewater. Its WebGPU demonstration provides a visual and numerical reference. Keep an authoritative CPU path for headless servers.

Study other strong real-time implementations. Compare, adapt, combine or invent methods on the same workloads. Consider continuous surfaces, local particle and grid methods, sparse updates, sleeping settled water, hierarchical oceans, voxel-aware geometry, multithreading, shared rendering and simulation data, CPU paths and optional GPU compute. Check licenses and attribution before reuse. Keep the best measured result that preserves the required experience.

### 41 Three layers and one standalone mod

| Layer | Responsibility |
| --- | --- |
| [Horizon](https://github.com/horizon-rust/horizon) | General engine capabilities, reusable mod interfaces, optimizations and bug fixes. Keep any proposed contributions useful and independently testable without Flow. Explicit approval is required before upstream submission. |
| [Experimental Flow fork](https://github.com/TheApple05/Flow) | Maintain a working environment for unrestricted research, integration and verification across rendering, engine internals, networking and simulation. Isolate experimental changes and track their removal. |
| **Flow.hmod** | Own the fluid model, water rules, rendering, sound, gameplay, saved data, settings and environmental systems in the native Rust mod wherever technically possible. Keep testing and releasing standalone builds on stock Horizon as compatible features land. |

Use the [Horizon Modding Book](https://github.com/horizon-rust/horizon/blob/main/docs/modding/src/introduction.md) and [API roadmap](https://github.com/horizon-rust/horizon/blob/main/docs/design/mod-api/roadmap.md). For every missing interface, try supported alternatives, demonstrate the smallest remaining gap and test the ambitious implementation in isolation. Record each fork dependency, evidence, standalone path and removal test. Reduce those dependencies continuously. Upstream acceptance is never assumed. Keep Flow-specific behavior out of Horizon.

### 34 Developer customization

Flow supplies its own complete renderer. Honor the surrounding resource pack's visual context. Provide documented entry points for custom water shaders, simulation extensions, environmental effects and third-party integrations without editing Flow source. Automatic detection, conflict handling and bespoke integration for every shader or resource pack are outside this commitment.

### 35 Flow API

Design a modular, versioned API with documented contracts and working example mods. Server permissions govern every gameplay change. Keep rendering extensions client-side and make version and authority requirements explicit.

| Level | Capabilities | Example |
| --- | --- | --- |
| 1. Query | Read depth, level, velocity, pressure, temperature, composition and environmental conditions. | A gauge sampling a changing reservoir. |
| 2. Physical interaction | Register objects, hulls, displacement, forces, buoyancy, sources, pumps and machinery. | A large ship, a submarine with working ballast or a hydroelectric generator. |
| 3. Presentation | Extend water materials, shaders, particles, reflections and underwater effects. | A custom optical treatment sharing the world's water state. |
| 4. Simulation | Add fluid types, properties, algorithms and environmental systems. | Different densities, oil floating on water or temperature-dependent lava viscosity. |

### 36 Core and future work

**Flow** delivers the general fluid foundation, complete water simulation and Flow API. Design the interfaces now. Keep water the priority. These optional modules and terrain changes belong on the future roadmap.

| Future work | Scope |
| --- | --- |
| **Flow: Magma** | Temperature-dependent lava flow and viscosity, cooling, crust formation, glowing molten interiors and interaction with water. |
| **Flow: Engineering** | Specialized hydraulic machinery, infrastructure, sensors, automation and redstone integration described in [building and controlling water](#31-building-and-controlling-water). |
| **Flow: Elements** | Other liquids with configurable density, viscosity, temperature, surface tension, buoyancy and chemical or material interactions. |
| **Erosion and current damage** | Separately opt-in erosion of dirt, sand and gravel, and damage to weaker blocks under powerful currents. Expose rates and block resistance. Keep these off by default. Deliberate edits and normal explosion effects remain possible from the start. |

### Public development and completion

Use the existing independent public Git fork with Horizon history at [TheApple05/Flow](https://github.com/TheApple05/Flow). The default `flow` branch carries the project. `main` tracks the baseline, `origin` is Flow and `upstream` is Horizon. Verify the authenticated owner and remote before pushing. Preserve other forks, contributors' work, Horizon attribution and licenses. Keep the landing page, specification, roadmap and install guide easy to find.

Commit and push coherent increments and verified checkpoints regularly and before handoffs. Include source, tests, redistributable assets, tools, reproducible benchmarks, documentation and sanitized evidence. Review staged files and release contents. Exclude secrets, private worlds, personal data, build caches, unrelated changes and game assets without redistribution rights. GitHub is the durable home of the project.

Follow the [upstream and evidence process](FLOW-ROADMAP.md#keeping-the-record-current) at every milestone. Continue through the roadmap without waiting for another prompt between milestones. When one item is blocked, document the exact dependency, keep the last working version available and continue independent work.

**Completion means a tested, publicly downloadable `Flow.hmod` running on unmodified Horizon.** No custom engine binary, private patch, development checkout, unpublished dependency, optional module or showcase world may be required. Pass the [release checks](FLOW-ROADMAP.md#m5-standalone-release), including clean installation, multiplayer, performance, recovery and verification of the public download. Label incomplete versions as prereleases.

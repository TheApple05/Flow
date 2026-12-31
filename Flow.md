# Flow — from public Horizon fork to standalone water physics mod

## Start development

Act as Flow's lead developer. Start implementation now and own the work through a verified public release. This document is the project brief and acceptance checklist. Work through all five delivery milestones without waiting for another prompt between them. A plan, prototype, passing build or fork-only demo is an intermediate result. Erosion and block destruction stay on the future roadmap.

### Public repository and development history

1. Verify the authenticated GitHub owner, the live default branch of [horizon-rust/horizon](https://github.com/horizon-rust/horizon), the exact upstream `main` commit and any existing Flow work. Check relevant merged changes before implementing anything they might already cover.
2. Create a **public GitHub fork** from current upstream `main`, preferably named `Flow`. Reuse an existing dedicated Flow fork if present. Preserve unrelated forks, branches and local edits. If GitHub prevents creating a dedicated fork, report the specific constraint before repurposing any existing repository.
3. Use `upstream` for Horizon and `origin` for the public Flow fork. Keep a clearly identified Flow integration branch separate from the upstream baseline. Make the development branch, installation instructions and current project status easy to find from the repository landing page. Preserve Horizon attribution and license notices.
4. Publish this brief and a tracked roadmap at setup. Verify the public URL and remote commit, share them, then immediately begin the first playable milestone. Commit and push coherent changes throughout development and before handoffs. Keep the source, tests, mod assets, packaging scripts, documentation, reproducible benchmarks and supporting evidence on GitHub. No unique project work should exist only on one PC.
5. This assignment authorizes publication of Flow work and releases to the public Flow fork. Review staged files and artifacts before uploading. Exclude credentials, personal data, private worlds, unrelated work, build caches and assets without redistribution rights. Use reproducible test worlds and sanitized evidence. Keep publication to Horizon upstream separate and subject to explicit approval.

### Stay current throughout development

Fetch upstream at the start and resumption of work, at each milestone, after relevant upstream merges and before release. Record the upstream and Flow commit IDs and relevant merged PR commits. Compare new changes with Flow's rendering, fluid simulation, networking, persistence and mod API requirements. Retire redundant patches only after verifying equivalent behavior.

Integrate upstream advances on an isolated branch. Resolve conflicts deliberately, run affected regressions and verify the packaged mod before promoting the update. Preserve published history and other contributors' work. If an update breaks Flow, keep the last verified revision available, document the incompatibility and work through it. Recheck the latest upstream head before publishing and state exactly which revisions passed. A moving upstream must never silently change the baseline during a benchmark.

### Work until the result is usable

Track each requirement with its status, implementation commit, test evidence and remaining gaps. At meaningful checkpoints, report what changed, what was observed in-game, the public commit or artifact link and what comes next. Continue independent work when one item is blocked. If a decision or external dependency genuinely prevents further progress, document the smallest missing condition and leave a pushed, reproducible checkpoint wherever access permits.

## Product brief

Build **Flow**, a real-time water physics mod for [Horizon](https://github.com/horizon-rust/horizon). Make water behave convincingly enough to compete with leading real-time simulations while keeping Minecraft's scale, visual identity and freedom to build. Target every device that can run Horizon and **zero measurable loss of performance** against unmodified Horizon.

The defining scene is a player opening a dam above a village. The reservoir falls, water accelerates through the opening, a boat turns in the current, and a flood spreads around buildings. A second player sees the same flood. Close the gate and the water settles. Come back after unloading the chunks and restarting the world. The new water levels should make sense, the buildings should be intact, and the spring-fed waterfall upstream should still be running.

### Keep Horizon a foundation for mods

Use the experimental fork to develop and test engine integration. Keep Flow's solver, gameplay, visuals, configuration and saved data in mod-owned code from day one. Use the [Horizon Modding Book](https://github.com/horizon-rust/horizon/blob/main/docs/modding/src/introduction.md) and [API roadmap](https://github.com/horizon-rust/horizon/blob/main/docs/design/mod-api/roadmap.md) to map the interfaces needed for simulation, rendering, networking and persistence. Exercise a native Rust `.hmod` on unmodified Horizon in the first milestone and repeat that check as features land. Track every dependency on a fork-only change and how to remove it.

Only general engine fixes, optimizations and reusable mod APIs belong in potential upstream changes. Keep those independently testable and separate from Flow. The final product must install on a compatible stock Horizon build without requiring the experimental fork. Provide a master switch that restores ordinary Horizon behavior when Flow is disabled. If an essential interface is missing, test supported alternatives and demonstrate the smallest remaining capability gap. Never assume upstream acceptance.

### Preserve the look of Symplect3D

Use [Symplect3D](https://github.com/tuzuminami/symplect3d) as the primary visual reference. Study its [open sea](https://github.com/tuzuminami/symplect3d/blob/main/examples/open_sea.rs), [rock pool](https://github.com/tuzuminami/symplect3d/blob/main/examples/rock_pool.rs) and [clear water](https://github.com/tuzuminami/symplect3d/blob/main/examples/clear_water.rs) examples. Preserve the way swells overlap, foam gathers and dissipates, spray falls back, and light moves across submerged terrain. Compare actual motion side by side, including the approach to a blocky shoreline.

Symplect3D uses prescribed wave motion in its rock pool example. Flow must compute how water responds to changing terrain, pressure and obstacles during play. Examine [Intertidal](https://github.com/jeantimex/Intertidal) and other strong real-time implementations. Reuse, adapt, combine or develop methods as the evidence warrants. Check licenses and preserve attribution. Compare candidate methods on the same scenes before committing to an architecture.

### Water and world rules

- **Infinite oceans, finite inland water.** Oceans can supply or receive water at their boundaries. Lakes, ponds, reservoirs, caves and placed water have finite volume unless explicitly fed. Opening a canal allows exchange. Sealing it leaves the trapped water finite. Count water entering and leaving each system so leaks and duplication are detectable.
- **Keep the world flowing.** Preserve natural streams, rivers, mountain springs, underground flows, waterfalls, fountains and player-built water features in existing worlds by default. Support persistent sources, rainfall, snowmelt and groundwater, configurable per world. Distinguish a protected supply from a finite pool or newly placed bucket. Test old saves and explain ambiguous cases before converting them. A blocked outlet must redirect or back up the flow. A genuinely drained basin must stay drained.
- **Pressure and displacement.** Connected basins equalize when conditions allow. Water responds to elevation, submerged openings, confined passages and available pressure. Demonstrate a working water tower and pressure-fed fountain. Every block placed or removed in contact with water changes the space available to it. Conserve displaced volume even when limiting wave height or tuning impulse sensitivity.
- **Motion at every scale.** Sheltered ponds can remain calm. Wind, rain, depth, terrain and storms drive ripples, swells, breaking surf and extreme waves. Jumping, swimming, boat wakes, TNT and sudden terrain displacement produce proportionate responses, up to tsunamis when justified. Waterfalls form continuous streams with turbulence, mist, foam, spray and bubbles at impact. Update the flow when a player reroutes it.
- **Protect builds.** Ship the initial version with no water-driven erosion or block destruction. Water can flood a building without dismantling it. Preserve the effects of deliberate terrain edits and explosions.

### Gameplay, appearance and multiplayer

Give boats buoyancy, rocking, tilt and optional capsizing. Model density-based floating and sinking, currents, undertows, waves carrying entities ashore, drowning hazards and underwater explosion pressure. Let world owners toggle each gameplay consequence independently.

Offer three visual styles using the same physical state. Aim for smooth water with Minecraft colors and textures as the starting preset. Also provide a photorealistic Symplect3D-inspired style and a voxelized style. Make biome tint, depth color, transparency, refraction, underwater lighting, caustics, sediment, muddiness, algae, storm effects and temperature-driven freezing individually configurable. Keep gameplay-affecting settings under world authority.

Develop single-player and multiplayer together from the first playable milestone. On supported servers, the server owns water volume, flow, hazards and entity forces. Use client prediction and correction where useful. Test two players interacting with the same water, players far apart, latency, late joins, reconnects and chunk boundaries. On vanilla or unsupported servers, offer only local visual effects consistent with the server's water and movement rules. Never imply a client-only flood changes gameplay.

### Performance is an acceptance criterion

Target **zero measurable regression in FPS, frame times and server tick performance with Flow enabled**. Provide automatic scaling and manual overrides. Investigate sparse updates, sleeping settled water, adaptive resolution, efficient distant oceans, shared simulation and rendering data, and CPU or GPU execution. Support headless servers and hardware without a discrete GPU. Keep authoritative physics independent of client graphics quality.

Measure unmodified Horizon, the development build with Flow disabled, and Flow enabled. Match revisions where applicable, world copies, camera paths, weather, view distance, resolution and inputs. Repeat runs and report normal variance, average and 1% low FPS, frame-time spikes, server tick times, memory, network traffic and water balance. Include idle scenes, dense moving water, floods, storms, TNT and separated multiplayer activity.

Establish measurement tolerances before judging results. Report results per tested hardware tier and distinguish inconclusive measurements from demonstrated parity. Check for delayed floods, missed interactions, unstable surfaces and visible quality loss alongside speed. Do not count skipped required work as an optimization. Document any remaining cost and untested hardware.

## Delivery roadmap

1. **Prove the water model in Horizon.** Connect two basins at different water levels through a submerged gate. With no external supply, verify that opening it equalizes the levels without changing total volume. Then feed one basin with a protected waterfall, account for its inflow and let two clients operate the gate. Verify water levels, flow and agreement between players after closing the gate, unloading chunks and restarting. Capture a baseline and a short in-game comparison. Verify the mod packaging path alongside this experiment.
2. **Expand to living worlds.** Implement the full water cycle, ocean boundaries, terrain displacement, existing-world preservation and long-distance flow. Test a diverted river, sealed cave, player fountain, bucket, ocean canal and dam breach.
3. **Complete gameplay and visuals.** Deliver the interactions, weather, three visual styles and individual controls. Compare coast, shallow pool, waterfall, boat wake and storm footage against the references. Test underwater views and transitions between nearby and distant water.
4. **Optimize and verify throughout.** Start measurement in milestone one. Stress large oceans, sustained flooding, explosions and dispersed players. Investigate the largest measured bottleneck, compare alternatives and independently review promising gains. Keep iterating until targets are met, credible improvements no longer justify their tradeoffs, or a concrete blocker remains. Record the best verified result and unresolved gaps.
5. **Deliver the standalone mod.** Install the packaged `Flow.hmod` on clean, compatible stock Horizon clients and a server. Repeat the defining scene. Verify disable, re-enable, removal and world recovery on save copies. Supply the package, source, setup and migration instructions, supported versions, reproducible benchmarks, comparison clips and known limits.

**Future roadmap only** — Add opt-in natural erosion of dirt, sand and gravel, current-driven damage to weaker blocks, and configurable erosion rates and block resistance. Keep these disabled by default and outside the initial release.

## Public release and definition of done

- **Prove independence.** From a clean environment, install the exact release candidate on unmodified Horizon using the normal mod installation path. Require no custom engine binary, private patch, development checkout or unpublished dependency. Verify single-player, a dedicated server with two clients, and visual-only behavior on an unsupported server. Repeat the dam and waterfall scenario, restart, reconnect and removal tests.
- **Publish a reproducible release.** Tag the tested commit on the public Flow fork. Publish a GitHub Release containing `Flow.hmod`, a source archive, SHA-256 checksums, supported Horizon versions, installation and removal instructions, migration guidance, test results, comparison footage and known limitations. Label incomplete builds as prereleases. Do not claim unverified hardware coverage or performance parity.
- **Verify the handoff.** Download the published mod from the public release, verify its checksum and smoke-test that download on a clean stock installation. Confirm public access to the repository and artifacts. Return direct links to the repository, release, mod download, compatibility notes and evidence, with the exact Flow and Horizon revisions tested. Clearly identify any unmet acceptance criterion.

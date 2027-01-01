# Boat dynamics in Cascade Cove

**Experimental in 0.2.0-alpha.2.** This work still needs gameplay checks. The 0.2.0-alpha.1 packages do not contain it. Test on a fresh copy. A saved boat or changed hull rule writes a newer shore format. An older package cannot read that format.

The combined branch includes [seasonal spring and rainfall budgets](supplies.md), [the shelf and tray repair](README.md#pools-above-the-shore), [underwater lighting](underwater.md) and hull poses. The merged code passed SDK type checks and 44 isolated water and hull tests. The independent save reader recognized a one-boat FCS6 save and three FCS5 saves with 99, 374 and 64 ledges. The last retained 109,647 units inside the test tray. Verify live boarding, immersion and restart on the same build before relying on these features.

## What to try

1. On an active shore, float a boat and board it. Put the same model beside it with a chest and add heavy blocks. Compare their drafts with `/flow hull <x> <y> <z>` within four blocks of each boat. Try `/flowboats` on each client to check received poses and successful draws.
2. Try `/flow shoreeffect rocking false`, then turn it back on. Add a wave from the side. Compare a head-on wave, a glancing wave and a stationary pool.
3. With a whole-save backup, enable `capsize`, `flooding` and `sinking` separately using the same command. All three start off. `sink` is a separate rule for dropped items. Check the onboard amount, turn off flooding and follow that water back to the pool. An overturned hull should shed its riders and refuse boarding. Use an empty main hand on the hull to right it. Repeat after a server restart.
4. Repeat from the second player’s view. Check the boat’s pose, contents, passengers, movement, wake and ability to board. Remove the boat and verify the ledger. Preserve the logs of any failed client model loads. Test with the default appearance and with rendering disabled.

## Implementation limits

- The [local motion model](../../flow/src/vessel.rs) samples bow, stern, port and starboard. It resolves draft, heave, pitch, roll, current deflection and alternating paddle impulses. Steering retains Horizon's heading. Angular response and displacement run on the server. The [load calculation](../../flow/src/craft.rs) uses passenger count and up to 27 slots, with a density estimate and a one-second cargo refresh. Strokes use speed as a proxy for input.
- The [client](../../flow/src/shore/hulls.rs) asks Horizon for the installed model and texture of a supported boat or raft. It uses the host's retained model interface. No model or texture is distributed. The [stock draw path](https://github.com/horizon-rust/horizon/blob/66610a21ef0f07dd79a9c333f58d96a10c3b4186/crates/horizon-client/src/game/entities/boats/mod.rs) owns the usual water mask, damage animation, shadow, outline and passenger transforms. Check those carefully when Flow takes over a draw. Standard picking and collisions keep Horizon's bounds even if the simulation rolls the hull. This leaves oriented collisions, full rotation of seated riders and free yaw control open.
- One managed shore tracks at most 24 hulls. A full update is 365 bytes plus transport overhead. A boat carries up to 3,072 of the shore’s 4,096 units per block. A boat leaving the managed water returns its load to the last berth or its open neighbor. If blocked it stays in the saved balance until there is space. Floating shelves and the separate regional solver retain their previous motion model. Long-distance hull transport remains open.
- A pose message carries local entity IDs, angles, water and boarding state. The durable record uses the boat's persistent identity and includes the water composition. Session IDs are rebuilt on rejoin. The visual client rejects duplicate, oversized and incomplete observations.

## Checks so far

The new `--boats` route in [flow_loopback.py](../../tools/flow_loopback.py) uses the dedicated server options with `--showcase CascadeCove.zip`. It looks for the same boat in both views and tests boarding, a chest load, wave spacing, a restart and an empty-hand rescue. This route is pending gameplay verification.

The isolated pose checks passed two more cases for a total of 42. A separate moored-hull calculation applied four pulses of 13 blocks each against one side. At intervals of one and two ticks it inverted. At four and eight ticks the largest rolls were 0.59 and 0.41 radians. These inputs constrain the live experiment. A freely moving boat may respond differently.

Both the gameplay and client-only projects passed Rust metadata checks against Horizon `66610a21ef0f07dd79a9c333f58d96a10c3b4186`. The [save exercise](../../flow/src/shore/codec.rs) put 740 units into a boat, restored its inversion, blocked its berth, opened a route back to the pool and ran the return twice. The balance stayed exact. The independent [water reader](../../tools/flow_water_check.py) reported 15,831,917 units including the 740 aboard, refused five invalid records and read three earlier saves at 13,353,741, 13,688,278 and 13,990,239 units. No player-visible result or performance claim follows from these checks.

# Existing streams and automatic physics

**Development check.** A clock event alone gave the old automatic solver control over any nearby full source or flowing block that passed the sea and falling-state filters. That left the head of a waterfall exposed even when the falling column was protected. A neighboring gate edit could start the same conversion.

The new [automatic water record](../../flow/src/automatic.rs) tracks positions and last known levels of newly placed and explicitly admitted water. Legacy water keeps its normal ticks. The automatic solver treats it as a boundary. A gate beside a managed cell can wake the cell. A neighbor's unrelated fluid tick continues. The ocean still needs a registered inlet with an intact physical connection. The explicit basin preview remains the way to change an existing site's rules.

Only the water in the actual blocks counts towards finite volume. The record never repaints a saved cell. An unloaded entry waits. A changed entry is retired. At most two restart positions are checked per automatic pass. The last levels and displacement reserve use one save record. Old reserve-only data grants no new positions. The solver checks its 8,192-position capacity before committing a split and publishes changes to its record after the world write succeeds. There is no attempt to reconstruct arbitrary player intent from an unobserved edit or a mod that bypasses the normal change hooks.

The focused run passed 22 tests across automatic ownership, catchment, hydraulics and displacement. They cover an adjoining live stream and new drop, a registered inlet, a refused split at capacity, an allowed transfer at capacity, a truncated or duplicate record, a missing chunk and a changed level. The hooks passed a metadata check against the unmodified 66610a2 SDK. End-to-end gameplay still needs to exercise the command and player event paths.

## Restart test

Use a fresh isolated creative Overworld, with commands and the [controller](../../tools/flow_legacy.py). This deliberately replaces blocks near (14, 245, 6). Save and close normally between commands, then reopen the same copy.

```sh
python tools/flow_legacy.py --ctl HORIZON_CTL --socket ENDPOINT --out start.json --disposable
python tools/flow_legacy.py --ctl HORIZON_CTL --socket ENDPOINT --out return.json --resume --disposable
```

The first run makes an ordinary stream over a ledge and opens automatic mode. A three-block tank alongside it uses the new rules. After restart the gate must move those 24 eighths without changing their total. The old fall must drain when obstructed and resume when the obstruction is removed. Release automatic control at the end. Check the [cross-chunk drop](../../tools/flow_auto.py), [natural inlet](../../tools/flow_coast.py) and [fountain and spring review](../../tools/flow_review.py) on separate copies.

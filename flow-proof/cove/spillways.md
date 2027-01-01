# Overflow from a raised pool

[Cove reference views](recovery/README.md) · [Water record](../../flow/src/shore/codec.rs) · [Surface assembly](../../flow/src/shore/view.rs)

In the [view from below](recovery/diverted.png), strong outflow looks like a handful of blurred drops. The [unshaded view](recovery/geometry.png) also reveals a gap at the foot of the main fall.

## From the solver to the surface

The high pool stores water above the ordinary surface. Small outlet flows accumulate for up to twelve simulation steps before the solver releases a parcel. Each release carries that accumulated volume. Drawing a separate sphere for each parcel makes a steady stream look intermittent.

The new encoder looks for the position, age and velocity of a ballistic release at a wet edge. In that case, two reserved motion codes carry the face, offset and size. The short arc can be recovered from the measured positions and gravity. A normal particle and a tagged parcel each use eight bytes on the wire. A packet with the new records starts with FCV7. A matching client and server are required. The reader still accepts FCV2 through FCV6. The save format is unchanged by this rendering change.

The renderer joins compatible samples from the same outlet. It subdivides long intervals along the arc and narrows the stream as it accelerates. A dry or removed ledge drops the association. A bounce, a strongly deflected parcel or a missing discharge can separate the sheet into free drops. The main fall also keeps its terminal height when joining a neighbour, closing the gap caused by averaging the impact point with water still in the air.

## Saved-state comparison

We replayed a wet, saturated shelf from step 3,599 of the [cliff repair experiment](recovery.txt). A small isolated harness drove the production solver, packet reader and stream geometry. It recorded submitted corners in memory. No GPU, sound or world server participated.

| Measure | Three-step join window | Release interval from the solver |
| --- | ---: | ---: |
| Wet steps with at least one stream | 0 of 180 | 180 of 180 |
| Joined samples at height 63 | 0 of 9,836 | 8,967 of 9,836 |
| Unexpected stream on the removed shelf | 0 | 0 |

Repeated observations of a parcel count as separate samples. Total water continued to balance. All packets in these 240 steps stayed under 18,000 bytes. The [first result](spill-start.txt) prompted inspection of actual intervals and the [second run](spill-corrected.txt) exercised the fix. This result measures geometry only. It leaves appearance, cost and compatibility in the game open.

The permanent regression test `grouped_outflow_reaches_the_mesh_and_detaches_when_the_shelf_breaks` builds a separate 112-block fall and samples at the normal three-step network cadence. It exercises real grouped outflow and checks the loss of support. Other tests check all four directions, a reflected drop, separated trails, matching edges and the terminal heights of three neighbouring lanes. The next comparison should use the same client settings and camera as [the original shelf intervention](recovery/README.md).

# A breaker carries its own water

[Design](../../Flow.md#01-continuous-surfaces-and-breaking-water) · [Transfer](../../flow/src/breaker.rs) · [Flight](../../flow/src/surf.rs) · [Surface stitching](../../flow/src/shore/crests.rs) · [Independent accounting](../../tools/flow_water_check.py)

## What changes at the shore

The first Cove prototype extended a curved mesh beyond a steep cell. In this experiment, discharge across the face supplies the moving sheet. Once a lip separates it can cross air, hit a newly placed wall, lose contact with the rear of the wave or land several cells ahead. An isolated drop never reconnects across a missing section. The server still decides when the water leaves and where it lands with optics off.

The design draws on [Thürey et al. on connected sheets](https://www.research-collection.ethz.ch/items/f66299fc-6e4b-437e-8a0e-8545ecec48ff) and [Chentanez and Müller on splash coupled to a height field](https://matthias-research.github.io/pages/publications/hfFluid.pdf). The thresholds and integer transfers below are specific to Flow. This is an approximation for Minecraft.

## Water balance

One cubic block of water measures 4,096 units. Take the actual limited transfer across a face over 0.05 seconds. Divide by the wetted section above the sill and the time step to estimate normal speed. The front must be moving downhill into water, have enough speed relative to local depth and gravity, and be free of solid ice. Quiet water produces no airborne tip.

A qualifying front sends 5–21% of its transfer into flight, rounded to whole units. Only the remainder enters the immediate neighbor. Both portions carry the donor's freshwater and composition. If the limit of 128 connected parcels or the shared flight budget is reached, the entire transfer stays on the surface. The waterfall retains its reserved space.

Launch redirects part of the normal velocity upward. Each parcel follows gravity. A collision, reflection or more than 15 flight steps tears the strip. Detached water continues as ordinary spray. A landing transfers the mass to the pool once, gives the water a localized impulse and adds foam. Only the waterfall's own lanes can change the recorded waterfall impact.

## Checks

1. Compare a sealed channel under identical initial flow with and without room for a crest. Check the donor loss and add the receiving column to the airborne mass. Repeat in all four directions. Measure positive vertical rise and forward travel during descent. Require a single landing, no waterfall impact, no change in total freshwater and zero volume error on every step.
2. Add a high wall before the first crossing. Check that the water rebounds on the original side and stays below the top of the wall.
3. Stop during a breaking front. Run `python tools/flow_water_check.py PATH_TO_SHORE_BIN`. Compare `breaking_units` and `breaking` with the last matching `/flow surf` reading. They are subsets of airborne water. Never add them to the budget again. Reload and compare the subsequent flight and ledger to an uninterrupted control.
4. Record a close side view with optics off, then the same camera with Smooth. A missing segment must leave a gap. Neighboring segments at equal flight age should have a common seam. Repeat on two separate clients. Record the full near packet at maximum occupancy and inspect the distant transition.

The first two isolated checks passed. Integrated tests, footage and real multiplayer observations are pending. Older saves remain readable. A save containing a connected crest uses a new marker. Keep a whole-world copy before upgrading. Use matching clients and servers. The near stream still spends eight bytes per parcel. The ridge stream omits individual short-lived strips. Shallow flow and ballistic strips cannot capture the internal vorticity or full air cavity of a large barrel wave.

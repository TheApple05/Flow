# Water transfer in Horizon 26.4.1

[Alpha 3 coast, ice, buckets and visuals-only package](alpha3/README.md) · [Dedicated multiplayer](dedicated.md) · [Uncapped trials](uncapped.md)

[Alpha 2 dam, village, boat, spring, rain, canal, pressure, cross-chunk and restart tests](dam/README.md)

## Alpha 1

[Watch stock and Flow side by side](https://github.com/TheApple05/Flow/releases/download/v0.1.0-alpha.1/comparison.mp4) · [Capped frame measurements](performance.md)

![Stock retains the supply while Flow drains the reservoir](comparison.png)

All five public alpha 1 assets matched their staged SHA-256 digests on download. The downloaded mod was extracted and built in a new launcher instance. It reproduced the 800-unit result in a rendered session. The stock launcher reused an identical compiled group. The [updated instructions](../FLOW-GUIDE.md) use this tested installation route.

[First integrated solver](https://github.com/TheApple05/Flow/commit/0abe783e4a) · [Reproduction script](../tools/flow_basin.py) · [Two clients](two-clients.json) · [Restart](restart.json)

![Spring pouring into the left basin after closing the gate](basins.png)

These disposable tests used the December 30 Windows nightly, SDK `66610a21ef0f07dd79a9c333f58d96a10c3b4186`. The mod CLI built Flow against Horizon's prebuilt game. This Vulkan still comes from a separate run. The bedrock divider, invisible walls and sky platform are test fixtures.

## Observations

1. Placing 100 water blocks on the left produced 800 eighths. The closed gate held. The script reads real block levels independently of the server's counter.
2. Opening three submerged cells brought every non-gate column to a depth of 15 or 16 eighths. The left held 400, the right 376 and the gate 24. Total volume stayed at 800.
3. Closing the gate preserved all 800 eighths. An independent headless guest on a loopback LAN connection agreed on the closed gate, the amount on each side and the spring.
4. Activating a spring brought the total to 856 after 56 entered. At shutdown the world held 1,012 units. After restart, 180 newly supplied units brought the total to 1,192. The right basin still held 378.
5. In a separate unload test the owner moved 500 blocks away on each horizontal axis. Horizon reported the gate unloaded. The stored volume held at 1,136 until the player returned, then rose to 1,172.

One earlier rendered restore check missed water in a single jet cell. The column was flowing on inspection and the subsequent two-client world passed its restart check. Continuous jet shape needs more work. Deep reservoirs can take tens of seconds to settle. These tests do not measure performance or dedicated server behavior.

## Reproduction

Use a disposable creative Overworld with commands enabled, an isolated game folder and a matching Horizon client launched with `--control-socket PATH`. The script replaces blocks near (0, 180, 0) and changes the game mode.

Run `python tools/flow_basin.py --ctl PATH_TO_HORIZON_CTL --socket PATH --disposable`. For a multiplayer check place a second player with the same mod near the tank in spectator mode and add `--observer-socket GUEST_PATH`. Save, quit and reopen the same world. Repeat with `--resume` for the read-only check.

## Standalone alpha 1

The standard Windows launcher built both client and dedicated server from the files inside Flow.hmod. The [client run](alpha1.json) measured 800 units before, during and after gate movement, then 860 with 60 supplied. The server listened only on loopback and responded to an operator status check. After a separate disable and re-enable check the client reported 1,056 units with eight newly supplied. Counters start over when control changes. The native SDK test binary passed 15 tests. The two-client and screenshot results above are from an earlier development run. This package still needs dedicated multiplayer and matched performance measurements.

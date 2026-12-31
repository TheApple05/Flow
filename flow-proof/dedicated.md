# Two-player dedicated test

[Raw observations](dedicated.json) · [Basin controller](../tools/flow_basin.py) · [Reverse gate and village](../tools/flow_pair.py)

Both clients ran the Windows native [alpha 2 package](https://github.com/TheApple05/Flow/releases/tag/v0.1.0-alpha.2) on Horizon 26.4.1 nightly 66610a2. The dedicated launcher export ran on loopback with an allowlist. Each player had an independent headless client, game directory and operator account. The study measures replication on one PC, without added network latency. All counts are eighths of a block.

| Action | Server | What both players saw |
| --- | ---: | --- |
| Host opens closed basin | 800 | Water moves through three submerged blocks |
| Host recloses gate | 800 | 422 left and 378 right |
| Guest stops spring, then opens | 1,004 | 600 left, 380 right and 24 in the gate |
| Host recloses | 1,004 | 599 left and 405 right |
| New dam, guest opens | 4,488 | 3,789 upstream, 662 in village, 37 in transit |
| Host recloses | 4,488 | 3,758 upstream and 730 downstream |

Blocks outside the gate and water matched the original village through the flood. The guest started the upstream spring and disconnected. On reconnect, both clients still saw 730 downstream. The server continued adding water while the guest was over 500 blocks away and the host was nearby. With both players away, it reported missing chunks and held 5,052 units on two reads. Back at the site, 5,120 matched 4,488 plus 632 supplied.

After both clients disconnected, the server saved and stopped. After restart, independently sampled host and guest totals of 5,340 and 5,348 each matched the server at the corresponding read. Subtracting the new session's 128 and 136 supplied units gives the same starting total of 5,212. Both still saw 730 downstream.

For reproduction, use a disposable server and two clients with local control enabled and operator rights. Place the guest in spectator mode at (0.5, 188, 12.5) and the host in creative mode. Use the same arguments for both scripts. Run the second immediately after the first. Exact intermediate counts depend on elapsed time.

```powershell
$common = @('--ctl', $ctl, '--socket', $hostEndpoint, '--observer-socket', $guestEndpoint, '--disposable')
python tools/flow_basin.py @common
python tools/flow_pair.py @common --out village.json
```

For the travel check, disconnect and rejoin the guest, move the guest to (535,112,53), then move the host to (−430,100,−530). Wait for two missing-chunk reports from `/flow status`. Return both to (9.5,80,119.5), then save, stop and restart. Read status and sum water in the dam box on each client.

A separate stock Horizon server refused both alpha 2 gameplay clients as expected for a [both-side mod](https://github.com/horizon-rust/horizon/blob/main/docs/modding/src/how-to/native-mods/11-multiplayer.md). Disabling the physics in a save does not change that handshake.

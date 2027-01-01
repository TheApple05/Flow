# Upgrade a live spring and restore the old save

Windows x64 · 1 January 2027 · [Results](upgrade.json) · [Test procedure](https://github.com/TheApple05/Flow/blob/2842b4ba9381b492a8e98566f21791dfe284b3b4/tools/flow_recovery.py) · [Recovery instructions](../../../FLOW-GUIDE.md#automatic-physics-and-recovery)

**Back up the whole save with Horizon stopped.** Horizon offered to back up the world when we upgraded Flow. It opened the disabled copy directly when we removed Flow. Keep your own copy even if you expect a prompt.

Both native clients and the unmodified client used Horizon [66610a2](https://github.com/horizon-rust/horizon/commit/66610a21ef0f07dd79a9c333f58d96a10c3b4186). We created a disposable world with [0.1.0-alpha.3](https://github.com/TheApple05/Flow/releases/tag/v0.1.0-alpha.3), saved it with a protected spring running behind a closed gate, then launched separate copies. Each unit below is one eighth of a block.

| Step | Observed result |
| --- | --- |
| Stop the old client | An independent read of the saved blocks found 706 units upstream and 378 downstream. The initial 800 had risen to 1,084. |
| Open in [0.2.0-alpha.1](https://github.com/TheApple05/Flow/releases/tag/v0.2.0-alpha.1) | The warning named both versions. All 26 files in the **Back Up and Open** archive matched the closed original. The active spring added 48 units in 12 steps. The total reached 1,132 and the isolated side stayed at 378. |
| Review the existing water | The preview flagged the fountain as built. We kept it under normal rules and adopted the separate waterfall. The waterfall started at 247. Supply added 103. Removing the feed held the total at 350, then restoring it added six more. |
| Save, restart and release | The protection and feed were still present. After we released the barrier, the two measured stores changed from 29 and 374 to 2 and 401. Their combined 403 stayed constant. |
| Disable, restart, enable and disable again | The fountain retained its blocks. After re-enabling, the spring added 12 units to the 403, then reached 457 with 54 supplied. We stopped the client and copied that disabled world. |
| Open that copy in stock Horizon | No warning appeared and no automatic archive was written. The stream had 50 wet cells compared with 52 at the earlier disable check. The fountain survived. Stock water can change shape as soon as it starts ticking. |
| Restore the untouched backup using the old client | The original spring added 52 in 13 steps. The total reached 1,136 with 378 downstream. The source backups kept their original file digests. |

To repeat, use `python tools/flow_recovery.py --old OLD_CLIENT --new NEW_CLIENT --stock STOCK_CLIENT --ctl HORIZON_CTL --resources ASSETS --output NEW_DIRECTORY` with the three matching Windows installations and prepared 26.4.1 resources. Use an empty destination. The test creates its own saves.

This covers the integrated server, one older save layout and one protected build. The run had no pending displacement. Restoring a backup is different from opening a newer save in an old mod. A dedicated server, an occupied reserve, a newer runtime and other mod combinations still need separate tests.

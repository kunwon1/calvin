# The matches of steps C3, C4 and C5, on a rented server

Four timed matches through Levy at 8 s + 0.08, bounds [0, 5], at most 10,000 games each, 30 at once on an OVH C3-64. **Prepared, not run yet.** Each build stands on the one before it, so each match asks about one change.

| Match | New | Old | The question |
|---|---|---|---|
| `c3-null-move` | `bcb19f0` | `cd3e039` | Does it gain to pass only from the target up, and look less deeply after it? |
| `c4-late-moves` | `d4ad35c` | `bcb19f0` | Does it gain to reduce late moves by a formula? |
| `c5-history` | `a9e499e` | `d4ad35c` | Does it gain to hold moves tried in vain against them? |
| `c4-history` | `7549218` | `a9e499e` | Does it gain to let history steer the reductions? |

- **The bounds are [0, 5]** because Calvin is now above 2800 (decision 52).
- **A change that fails is taken out,** and those after it are then matched again without it.
- **To run it:** `sh results/search-matches-2026-12-23/prepare.sh`, then `cargo xtask cloud up c3-64 6` and `cargo xtask cloud run target/cloud-jobs/search-rules`.
- **`job.sh`** is the one of `results/capture-matches-2026-12-23`, with the new bounds. It also names programs in full on Windows, where a trial of it could not play.

**Tried before renting:** all five builds and all four matches, with 4 games each at 1 s + 0.01, on Windows. On a Linux server the same script, but for these changes, played the two matches of steps B3 and B4.

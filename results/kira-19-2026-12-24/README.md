# The round after kira-18

Steps D3 and E1 of the plan again, one size up. **Prepared, not run yet.**

## The question

kira-18 shows that twice the width pays on 107 million positions. Do more games by a better player pay again, and does twice the width once more?

| Network | Hidden numbers | Learns from |
|---|---|---|
| kira-18 | 128 | 107 million positions by kira-15 and kira-16 |
| `new-128` | 128 | about 215 million by kira-18 |
| `new-256` | 256 | the same |

## The run

1. **kira-18 plays eight sets of 320,000 games,** seeds 25 to 32, at 2,000 positions a move, with today's search.
2. **Two networks are trained** on all of them, with the lessons of kira-17 and kira-18: half search score, fade 0.998, ten times through.
3. **Each plays kira-18 on the clock:** 8 s + 0.08, bounds [0, 5], at most 6,000 games.
4. **If both pass, they play each other** in the same way.

**What decides:** a network goes into Calvin only if it passes on the clock. If both pass, the last match chooses, or the larger gain if it stays undecided.

**Why the old games are left out:** they are not on any computer, only their seeds are. Making the 107 million again would take as long as making as many new ones, and the new ones come from a player far ahead of kira-15 and kira-16.

**What it cannot tell apart:** more positions from a better player making them.

**To run it:** `sh results/kira-19-2026-12-24/prepare.sh COMMIT`, then `cargo xtask cloud up c3-64 6` and `cargo xtask cloud run target/cloud-jobs/kira-19`. Expect 3 to 5 hours; six at most.

**Tried before renting:** the whole job in miniature on Windows with the real programs. Its choice of the best two was tried on real result files of two networks that passed, since that failed in the round before. The tests of the network and the trainer also ran at 256 hidden numbers. Three fail there for harmless reasons: one holds the fingerprint of another width, one allows a rounding of 6.0 units where 256 gives 6.3, and one expects a little more from a training run on a few thousand positions. Their bounds need another look if a network of 256 is kept.

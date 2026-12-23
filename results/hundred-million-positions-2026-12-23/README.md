# Training on 100 million positions

The rest of step D3 of the plan. **Prepared on 2026-12-23, not run yet.**

1. **The network from the small test plays kira-15 on the clock** (`candidate.kira`, 27 million positions, 74 Elo better at a fixed number of positions a move; see `results/positions-a-move-2026-12-23/`). At most 4,000 games at 8 s + 0.08, bounds [0, 10]. If it passes, it plays the new training games, because a stronger player makes better ones. If not, kira-15 does.
2. **Games:** four sets of 320,000 at 2,000 positions a move, about 108 million positions. Set 21 is the one of the small test, made again by kira-15; its fingerprint must be the same. Sets 22, 23 and 24 are new.
3. **Two networks are trained on all four sets,** from different random beginnings, ten times through, at a rate of 0.001.
4. **Each plays the winner of the first match** at 10,000 positions a move, 8,000 games. The better one then plays it on the clock, at most 8,000 games, bounds [0, 10].

**What would decide:** a network goes into Calvin only if it passes on the clock. If the last one fails, the candidate stays the best, provided it passed.

**What it cannot tell apart:** whether a gain comes from more positions or from a better player making them. Both change at once, on purpose, because the aim here is the strongest network.

**To run it:** `sh results/hundred-million-positions-2026-12-23/prepare.sh COMMIT`, then `cargo xtask cloud up c3-64 5` and `cargo xtask cloud run target/cloud-jobs/hundred-million`.

**Tried before renting:** the whole job in miniature on Windows with the real programs, and on Linux with stand-ins, where one match failed on purpose and the last ran into the deadline. The first trial found that the second engine built was a copy of the first; the job now checks that each engine plays with the network it should.

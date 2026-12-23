# Training on 100 million positions

The rest of step D3 of the plan. **Run on 2026-12-23. Both steps up passed on the clock.**

## Result

| Match | Elo | Games | Verdict |
|---|---|---|---|
| 27 million positions against kira-15, 8 s + 0.08 | +91 ± 33 | 314 | passed |
| 107 million (first network) against 27 million, 10,000 positions a move | +99.4 ± 7.0 | 8,000 | |
| 107 million (second network) against 27 million, 10,000 positions a move | +96.2 ± 7.0 | 8,000 | |
| 107 million (first network) against 27 million, 8 s + 0.08 | +106 ± 33 | 284 | passed |

- **The best network is `all-seed1.kira`,** git blob `84bb79bb98b7333768c3308766b5d521d6af13df`, trained on 107,201,013 positions. With it inside, and the piece values of kira-15, Calvin's `bench` is 1566823. It is kira-17 now, and the network that taught it, `candidate.kira`, is kira-16.
- **How far it is ahead of kira-15 was not measured directly.** The two steps cannot simply be added, and a match on the clock that stops when it is sure tends to show a little too much.
- **Set 21 came out the same as in the small test,** to the bit. No game was lost on time in either match on the clock.
- **The server** ran the job in 1 h 6 min, about $1, and was deleted by it. Games took 32 minutes, training 16.

## The run as it was planned

1. **The network from the small test plays kira-15 on the clock** (`candidate.kira`, 27 million positions, 74 Elo better at a fixed number of positions a move; see `results/positions-a-move-2026-12-23/`). At most 4,000 games at 8 s + 0.08, bounds [0, 10]. If it passes, it plays the new training games, because a stronger player makes better ones. If not, kira-15 does.
2. **Games:** four sets of 320,000 at 2,000 positions a move, about 108 million positions. Set 21 is the one of the small test, made again by kira-15; its fingerprint must be the same. Sets 22, 23 and 24 are new.
3. **Two networks are trained on all four sets,** from different random beginnings, ten times through, at a rate of 0.001.
4. **Each plays the winner of the first match** at 10,000 positions a move, 8,000 games. The better one then plays it on the clock, at most 8,000 games, bounds [0, 10].

**What would decide:** a network goes into Calvin only if it passes on the clock. If the last one fails, the candidate stays the best, provided it passed.

**What it cannot tell apart:** whether a gain comes from more positions or from a better player making them. Both change at once, on purpose, because the aim here is the strongest network.

**To run it:** `sh results/hundred-million-positions-2026-12-23/prepare.sh COMMIT`, then `cargo xtask cloud up c3-64 5` and `cargo xtask cloud run target/cloud-jobs/hundred-million`.

**Tried before renting:** the whole job in miniature on Windows with the real programs, and on Linux with stand-ins, where one match failed on purpose and the last ran into the deadline. The first trial found that the second engine built was a copy of the first; the job now checks that each engine plays with the network it should.

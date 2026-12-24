# New lessons and a wider network

The first round of steps D5 and E1 of the plan. **Prepared, not run yet.**

## The question

The breakdown in `results/judgement-by-position-2026-12-23/` suggests two causes for Kira's timid judgement: lessons that fade, and a network too small to hold what they teach. This round tries both, each with and without the other:

| Network | Lessons | Hidden numbers |
|---|---|---|
| `old-64` | half search score, results fade by 0.998 a move | 64 |
| `new-64` | a quarter search score, no fade | 64 |
| `old-128` | as `old-64` | 128 |
| `new-128` | as `new-64` | 128 |

`old-64` is kira-17 itself. The other three learn from the same 107 million positions, with the same seed, rate and ten times through.

## The run

1. **The four sets of games are made again,** by the search of commit `461c1da`, which made them for kira-17. Each must have the fingerprint it had then, or the job stops.
2. **Three networks are trained,** and an engine is built around each. The width is a constant in the source, so the wide ones have a build of their own. Each engine is checked to play with its own network.
3. **New lessons against old, at each width:** 8,000 games at 10,000 positions a move.
4. **Each new network against kira-17 on the clock:** 8 s + 0.08, bounds [0, 5], at most 6,000 games. A wide network is slower, and only the clock counts that.
5. **The best two that pass play each other** in the same way.

**What decides:** a network goes into Calvin only if it passes on the clock. If two pass, the last match chooses, or the larger gain if it stays undecided. The breakdown by kind of position is made again for all four afterwards.

**What it cannot tell apart:** which of the two changes in the lessons did it. A second round is planned for that. The search's margins and piece values stay those chosen with kira-17, which favours kira-17 a little.

**To run it:** `sh results/lessons-and-width-2026-12-23/prepare.sh COMMIT`, then `cargo xtask cloud up c3-64 6` and `cargo xtask cloud run target/cloud-jobs/lessons-and-width`.

**A first try stopped after ten minutes, on 2026-12-23.** It let today's search play the games. The piece values have changed since kira-17's games were made, so set 21 came out different, and the job stopped at its first check, before any training.

**Tried before renting:** the whole job in miniature on Windows with the real programs, and on Linux with stand-ins, where two networks passed and played each other. The tests of the network and the trainer also ran at 128 hidden numbers. One fails there by design, because it holds the fingerprint of a network of 64.

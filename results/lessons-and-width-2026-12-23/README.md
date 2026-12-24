# New lessons and a wider network

The first round of steps D5 and E1 of the plan. **Run on 2026-12-24. The wider network passed on the clock; the new lessons are worse at both widths.**

## Results

| Match | Elo | Games | |
|---|---|---|---|
| `new-64` against `old-64`, 10,000 positions a move | -42 ± 7 | 8,000 | |
| `new-128` against `old-128`, 10,000 positions a move | -73 ± 7 | 8,000 | |
| `new-64` against kira-17, 8 s + 0.08 | -32 ± 15 | 1,306 | failed |
| `new-128` against kira-17, 8 s + 0.08 | -6 ± 8 | 5,238 | failed |
| **`old-128` against kira-17, 8 s + 0.08** | **+43 ± 16** | 1,076 | **passed** |

- **`old-128.kira` is the best,** git blob `594e40460e738d08a24e02ca1e90764ab89feac4`. It is worth its price in speed: about 15% fewer positions a second.
- **The new lessons lost at both widths,** and lost more in the wider network. The idea from the breakdown by kind of position, that flat lessons hold Kira back, is refuted for these two changes made together. Which of them does the harm was not measured.
- No game was lost on time. The four sets of games had the fingerprints they had for kira-17.
- **The server** ran the job in 2 h 47 min, about $2.40, and was deleted by it.

**The breakdown again,** medians for the better side in centipawns where Stockfish says +3 to +5 (`table.txt`, `taught.txt`):

| | kira-17 | `new-64` | `old-128` | `new-128` |
|---|---|---|---|---|
| Both queens | 141 | 174 | 143 | 182 |
| Endgame | 227 | 270 | 232 | 279 |
| Endgame, times both queens | 1.61 | 1.55 | 1.62 | 1.53 |

- The new lessons did what they were meant to: scores are 20 to 30% larger. But they are larger nearly everywhere alike, which changes few moves.
- `old-128` looks almost the same as kira-17 here and is 43 Elo stronger. **So this table does not show which network is stronger,** and a larger score is not a goal.

**A fault in `job.sh`,** which did no harm: its last line says that no network passed. It looks for `Elo:` at the start of a line, and Levy indents it. Had two networks passed, the last match would have failed.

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

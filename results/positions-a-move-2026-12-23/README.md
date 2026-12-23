# How long should Calvin think in its training games?

The small test that step D3 of the plan asks for, before generating 100 million positions. **Run on 2026-12-23. The answer: stay at 2,000.**

## Result

Each match is 8,000 games at 10,000 positions a move. Every network was made twice, from different random beginnings.

| At equal cost | First pair | Second pair |
|---|---|---|
| 5,000 against 2,000 | -82.7 ± 6.9 | -92.9 ± 7.1 |
| 10,000 against 2,000 | -171.4 ± 7.7 | -144.7 ± 7.5 |
| 10,000 against 5,000 | -74.2 ± 7.2 | -55.4 ± 7.0 |

| With equally many positions (5.6 million) | First pair | Second pair |
|---|---|---|
| 5,000 against 2,000 | +21.4 ± 7.0 | +6.1 ± 7.0 |
| 10,000 against 2,000 | +20.0 ± 6.9 | +40.0 ± 7.0 |

| Against kira-15 | |
|---|---|
| 2,000 | **+73.9 ± 7.0** |
| 5,000 | -7.2 ± 6.8 |
| 10,000 | -94.0 ± 7.2 |

- **More games beat better games** by a wide margin at this size.
- **A position is worth more when it was thought about longer,** by about 14 Elo at 5,000 and 30 at 10,000, but costs 2.5 and 5 times as much.
- **Not shown:** that this still holds at 100 million positions, where more data helps less. Nothing here says that another setting would overtake 2,000 there, so 2,000 stays. Worth asking again once more data stops helping.
- **Luck in training matters:** the same comparison with other random beginnings differed by up to 27 Elo, more than the error of either match. A single pair of networks cannot settle a difference that small.
- **One round on the fixed search beat kira-15.** The network is `2000-seed1.kira`, git blob `c491bd34e215440b08c915564f0b46064c877347`, trained on 27,150,577 positions. It has not played on the clock and is not adopted. It can be made again from seed 21 with the settings below.
- **The three sets took 495, 503 and 514 seconds** to make, so the cost was equal to within 4%.
- **The trainer** gave the same network in all eight timings; `trainer.txt` and `PERFORMANCE.md`.
- **The server** ran for 1 h 45 min, about $1.60, and was deleted by the job.

## The test as it was planned

Training games have been played at 2,000 positions a move. Thinking longer gives better games and better scores to learn from, but fewer of them for the same money. This test compares 2,000, 5,000 and 10,000.

| Positions a move | Games | Positions to train on, about |
|---|---|---|
| 2,000 | 320,000 | 27 million |
| 5,000 | 128,000 | 10 million |
| 10,000 | 64,000 | 5 million |

- **Equal cost:** each of the three looks at the same number of positions in all, so it takes about as long. In the rehearsal they took 6.8, 6.9 and 7.4 seconds.
- **The games** are played by kira-15 with the search of 0.4.0, seed 21.
- **Two questions:**
  1. *Which is best for the money?* Networks trained on all of each set play each other.
  2. *Is a position worth more when it was thought about longer?* Networks trained on equally many positions of each play each other. This matters because more positions help less and less, so what is best at 27 million may not be best at 100 million.
- **Training** is as in a learning round (rate 0.001, half score and half result), for about the same number of steps for each network: 10, 25 and 50 times through the full sets. The epoch that did best on games kept aside counts.
- **Two networks of each kind,** from different random beginnings, to see how much is luck.
- **13 matches** of 8,000 games at 10,000 positions a move, through `levy networks`, with about ±7 Elo each. Three of them are against kira-15.
- **Along the way,** the trainer of step D1 is timed with 1, 8, 16 and 32 threads.

**What would decide:** the setting whose networks win at equal cost, unless the second question shows that another would overtake it with more data. Differences below about 10 Elo count as a tie, and then 2,000 stays.

**To run it:** `sh results/positions-a-move-2026-12-23/prepare.sh COMMIT` puts the folder together in `target/cloud-jobs/positions-a-move`. Then `cargo xtask cloud up c3-64 5`, which states the price and asks, and `cargo xtask cloud run target/cloud-jobs/positions-a-move`. The server deletes itself when the job ends.

**Tried before renting:** the whole job in miniature on Windows with the real programs (the third match kind lost every game, as networks from 10,000 positions should against kira-15), and on Linux with stand-ins, where one match failed on purpose and one ran into the deadline. Both stopped only themselves.

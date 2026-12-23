# How long should Calvin think in its training games?

The small test that step D3 of the plan asks for, before generating 100 million positions. **Prepared on 2026-12-23, not run yet.**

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

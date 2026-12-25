# The game review, as one job

Plays one build of Calvin against the outside engines, has Stockfish judge every move, and prints every measure beside those of an earlier review. It does what the review of 2026-12-21 (`results/game-review-2026-12-21/`) did by hand with seven scripts, and answers `docs/operations.md`, item 22.

**Stockfish only judges (decision 45).** Nothing it says goes into Calvin, into training or into tuning.

| File | What it is |
|---|---|
| `prepare.sh` | Puts the job's folder together: `sh results/game-review-tool/prepare.sh COMMIT BENCH [BEFORE]`. Rents nothing |
| `job.sh` | Runs on the server: sets up, checks the opponents, builds, plays, reviews |
| `review.py` | Every step of the review, and the report |
| `opponents.txt` | Name, address, fingerprint and program of each opponent |
| `positions.jsonl` | 3,541 saved positions with Stockfish's score: every eleventh of Calvin 0.3.0's match moves on 2026-12-21, repeats left out |
| `calvin-0.3.0.json` | The measures of Calvin 0.3.0, to compare with |

**To run it:** `prepare.sh`, then `cargo xtask cloud up c3-64 6`, which states the price and asks, then `cargo xtask cloud run` with the folder that `prepare.sh` names. Expect about 3 hours, from the earlier runs. The report is `report.txt`, and `review/numbers.json` is what the next review compares with.

## What it measures

- **Strength:** the rating on the CCRL Blitz scale that best explains the scores, with its 95% error counted over pairs of games; the score against each opponent.
- **Accuracy:** blunders, mistakes, inaccuracies and average centipawn loss: over all, by phase, opponent, colour, time left and depth.
- **Blunders:** each kind, by phase; how many Calvin did not see; the piece moved; how many of the unseen ones more search avoids.
- **Conversion and defence:** games from +3 not won, from -3 not lost; what was given back after the peak, and the kind of position there; how draws ended.
- **Judgement:** Calvin's score against Stockfish's, in the games and on the saved positions; the scale by phase; won positions it does not recognise; what a score of its own turned out to be worth.
- **Clock and search:** time losses, time left, time a move and depth by phase; how much longer each depth takes than the last. `bench.txt` has the speed.

The definitions are those of the review of 2026-12-21, section 2.

**Left out of item 22's set,** because they come from elsewhere: self-play matches and bare-king checks (the learning rounds), Lichess results (`review.py` reads Lichess games too, but the job plays none), and measures of training.

## The opponents

Changed on 2026-12-23, because Calvin 0.5.0 had grown about 300 stronger than the best of the old seven. Lynx 1.3.0 stays, to tie the new reviews to the old. Ratings are those of the CCRL Blitz list on that day, for one processor.

| Opponent | CCRL Blitz |
|---|---|
| Lynx 1.3.0 | 2652 |
| Zahak 6.2 | 2825 |
| Tcheran 6.0 | 2962 |
| Lynx 1.7.0 | 3119 |
| Zahak 8.0 | 3161 |
| Tcheran 7.0 | 3234 |

**Lynx 1.5.0 (2819) was taken out on 2026-12-25:** 30 copies started at once did not all answer, twice (`docs/quirks.md`). Calvin 0.6.0 is level with the strongest, so the next review needs some rated 3300 to 3500.

Each of the new ones was started on Linux, answered `uci` and `isready`, and played a move on the clock. Their source code was not read. **Against stronger opponents the counts of blunders, wins from +3 and the like are not comparable with earlier reviews;** the rating and the saved positions are.

## How it was checked, 2026-12-22

- **On last review's saved verdicts** the program gives the numbers of that review: 731 games, 498 blunders and their kinds, 46 games from +3 not won, how those draws ended, the scale table, and a rating of 2499.
- **Two differences, both understood:**
  - The old table of Calvin's score minus Stockfish's was labelled as match games but held the Lichess games too: +18 with them, +17 without.
  - The rating's error is ±30, not ±35, because the two games of a pair are now counted together.
- **Judging again** three of the games gave the same 94 moves, with small differences in Stockfish's scores (7 centipawns in the middle).
- **The whole job was rehearsed on Linux** with the real opponents, Stockfish and fingerprints, and stand-ins for fastchess, Calvin and the installing. Still untried: real matches started by this script on a server.
- **Again for `fb765ea`** (step C2): the rehearsal on Linux once more, and on Windows eight real games against Blunder 7.1.0 at 5 s + 0.05, with every step of the review and the report on them.

`calvin-0.3.0.json` holds the 700 match games only, so that a new review compares like with like. Its scores are in centipawns: Calvin 0.3.0's own unit is turned into them as in `centipawns.md` of that review.

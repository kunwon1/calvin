# Game review of Calvin 0.3.0, 2026-12-21

Stockfish 19 judged every move Calvin 0.3.0 made after the opening book, in 731 games against other engines, in order to find, sort and count its mistakes. This is the first review of its kind. It was run on David's instruction, and its findings were reviewed before any change to the engine.

**Stockfish was used only to judge moves (decision 45 in PLAN.md).** None of its evaluations went into training data, into the engine, or into tuning anything. A fix that this review points to must still be learned or come from search (principle 1).

Contents of this folder:

| Path | What it is |
|---|---|
| `README.md` | This report: method, definitions, every result, uncertainties, and how to reproduce it |
| `summary-output.txt` | Output of `scripts/summarise.py` |
| `classify-output.txt` | Output of `scripts/classify.py` |
| `features-output.txt` | Output of `scripts/features.py` |
| `data/match-games.pgn.gz` | The 700 match games, as fastchess wrote them |
| `data/lichess-games.pgn.gz` | The 33 Lichess games, as lichess-bot saved them (two were aborted and have no moves) |
| `data/moves.jsonl.gz` | Stockfish's verdict on every analysed Calvin move, one JSON object per line |
| `data/blunders.jsonl.gz` | The 498 blunders, each with its type and Stockfish's best reply line |
| `scripts/` | The analysis scripts and the cloud job that ran the main analysis |
| `own-analysis.md` | Claude's follow-up questions on this review, and its recommendations |
| `own-output.txt`, `scale-output.txt`, `deeper-output.txt` | Outputs of `scripts/own.py`, `scale.py` and `deeper.py` |
| `data/deeper.jsonl.gz` | Calvin's choices when re-searching its unseen blunders, at two budgets |

## 1. The games

| Source | Games | Calvin moves analysed | Time control | Calvin's score |
|---|---|---|---|---|
| Lynx 0.13.0 (CCRL Blitz 1630) | 100 | 4,211 | 2 min + 1 s | 99.5% |
| Lynx 0.16.0 (1972) | 100 | 5,128 | 2 min + 1 s | 94.0% |
| Blunder 5.0.0 (2016) | 100 | 6,578 | 2 min + 1 s | 86.0% |
| Lynx 0.19.0 (2343) | 100 | 7,446 | 2 min + 1 s | 67.0% |
| Blunder 7.1.0 (2387) | 100 | 7,403 | 2 min + 1 s | 64.0% |
| Lynx 1.3.0 (2652) | 100 | 7,193 | 2 min + 1 s | 36.0% |
| Blunder 8.0.0 (2653) | 100 | 6,671 | 2 min + 1 s | 37.5% |
| Lichess bots and people | 31 | 1,507 | various | 67.7% |
| **All** | **731** | **46,137** | | |

- The match games are those of `results/outside-yardstick-2026-12-21.txt`: Calvin 0.3.0 with kira-15, Hash 16, under fastchess v1.8.3-alpha on rented servers.
- Each match game began from an 8-move opening of `8moves_v3.pgn`, and fastchess marks those moves `{book}`. They are not Calvin's choices and were not analysed.
- The Lichess games are every game calvinbot9000 played on 0.3.0 from 12:29 local time on 2026-12-21 until the review. Their openings are Calvin's own, and every move was analysed.

## 2. Method

**Engine and settings.**
- Stockfish 19, the official `stockfish-linux-x86-64-universal` build, SHA-256 `9defc0d4e55d49c65a6d042f3e571a39fcea499ade6dbe741b53b8c65e03611f`. It was checked by that fingerprint on the server, and is logged in PROVENANCE.md.
- One thread and 64 MB of hash per Stockfish process, 30 processes on an OVH C3-64 (32 processors, Ubuntu 24.04).
- 250,000 nodes per position, which is about depth 18 to 20.
- Run with python-chess 2.0.0 by `scripts/analyse.py`, through the job `scripts/cloud-job.sh`. The run took 13 minutes, plus 20 seconds of setup, and cost about $0.20.

**What was evaluated.**
- Every position from the first non-book move to the end of each game, once each.
- Each Calvin move gets Stockfish's score of the position before it and after it, both from Calvin's side.
- Finished positions are scored exactly: ±10,000 for checkmate and 0 for a draw. Stockfish's mate scores are mapped to ±10,000 minus the distance to mate.

**Grading a move.** Each score is turned into winning chances between −1 and +1:

> chances(cp) = 2 / (1 + exp(−0.00368208 × cp)) − 1

This is the formula Lichess uses. A move's loss is chances(before) − chances(after), counted only when positive.

| Grade | Loss of winning chances |
|---|---|
| Blunder | 0.3 or more |
| Mistake | 0.2 to 0.3 |
| Inaccuracy | 0.1 to 0.2 |

The **average centipawn loss** is the drop in Stockfish's score, with scores capped at +1,000, averaged over every move. Moves in positions already decided by a mate score are counted as 0.

**Phase of a position**, judged on the board before Calvin's move:
- **Endgame:** at most 4 queens, rooks, bishops and knights on the board, or at most 6 and no queens.
- **Opening:** otherwise, before ply 30 (move 15).
- **Middlegame:** everything else.

**Calvin's own view.**
- From the match games: fastchess records Calvin's score, depth and thinking time after each move, as `{+0.32/10 5.825s}`. Calvin's remaining clock is rebuilt from those times and the increment.
- From the Lichess games: lichess-bot records Calvin's score and depth in a side line beside each move, and its clock.

**Classifying a blunder** (`scripts/classify.py`). For each blunder, Stockfish searched the position after Calvin's move for 400,000 nodes. Its best line of up to 10 plies was played out and sorted into the first type that fits:

| Type | Test |
|---|---|
| Allows mate | Stockfish's score is mate against Calvin |
| Lets a pawn promote | The opponent promotes within the line |
| Leaves material hanging | Calvin loses 2 points or more of material (pawn 1, knight 3, bishop 3, rook 5, queen 9), starting with the opponent's first reply |
| Walks into a combination | Calvin loses 2 points or more of material, but later in the line |
| Positional or long-term | None of the above within the line |

These counting values belong to the analysis only. Nothing like them is in Calvin.

**"Calvin did not see it."** A blunder counts as unseen when Calvin's own score after its move was at least 150 centipawns higher than Stockfish's.

**How won games ended** (`scripts/classify.py`). For every drawn game in which Stockfish had Calvin at +3 or better before one of its moves, the final position was examined. The game is put down to stalemate, insufficient material, the fifty-move rule (halfmove clock 100 or more), threefold repetition, or "other".

**Passed pawns** (`scripts/features.py`, `scripts/summarise.py`). A pawn is passed if no enemy pawn stands ahead of it on its own file or either neighbouring file. For each move, the number of passed pawns on each side is compared.

## 3. Results

### 3.1 Overall

| | Per game |
|---|---|
| Blunders | 0.68 (498 in all) |
| Mistakes | 0.84 |
| Inaccuracies | 2.57 |
| Average centipawn loss | 44.4 per move |

### 3.2 By phase

| Phase | Moves | Blunders per 100 moves | Mistakes per 100 moves | Average centipawn loss |
|---|---|---|---|---|
| Opening | 5,365 | 0.69 | 1.47 | 16.9 |
| Middlegame | 16,063 | 2.05 | 2.43 | 45.5 |
| Endgame | 24,709 | 0.53 | 0.59 | 49.6 |

### 3.3 By opponent

| Opponent | Games | Score | Blunders per game | Average centipawn loss |
|---|---|---|---|---|
| Lynx 0.13.0 | 100 | 99.5% | 0.29 | 14.4 |
| Lynx 0.16.0 | 100 | 94.0% | 0.50 | 24.4 |
| Blunder 5.0.0 | 100 | 86.0% | 0.61 | 20.8 |
| Lynx 0.19.0 | 100 | 67.0% | 0.78 | 42.0 |
| Blunder 7.1.0 | 100 | 64.0% | 0.94 | 39.5 |
| Lynx 1.3.0 | 100 | 36.0% | 0.78 | 61.3 |
| Blunder 8.0.0 | 100 | 37.5% | 0.97 | 85.6 |
| Lichess | 31 | 67.7% | 0.35 | 71.9 |

### 3.4 By colour

| Colour | Games | Blunders per game | Average centipawn loss |
|---|---|---|---|
| White | 363 | 0.68 | 49.1 |
| Black | 368 | 0.68 | 40.3 |

### 3.5 By Calvin's remaining clock (match games)

| Clock | Moves | Blunders per 100 moves | Average centipawn loss |
|---|---|---|---|
| 10 to 30 s | 13,099 | 0.51 | 61.1 |
| 30 to 60 s | 17,918 | 1.17 | 45.6 |
| over 60 s | 13,613 | 1.55 | 23.6 |

No move was made with under 10 seconds left.

### 3.6 By Calvin's search depth

| Depth | Moves | Blunders per 100 moves |
|---|---|---|
| up to 6 | 2,187 | 0.05 |
| 7 to 8 | 933 | 1.18 |
| 9 to 10 | 9,795 | 2.62 |
| 11 to 13 | 22,783 | 0.80 |
| 14 and deeper | 10,377 | 0.43 |

### 3.7 Blunder types

| Type | Blunders | of which unseen by Calvin |
|---|---|---|
| Positional or long-term | 445 | 244 |
| Walks into a combination | 24 | 20 |
| Leaves material hanging | 21 | 9 |
| Lets a pawn promote | 5 | 3 |
| Allows mate | 3 | 2 |
| **All** | **498** | **278** |

| Type | Opening | Middlegame | Endgame |
|---|---|---|---|
| Positional or long-term | 36 | 289 | 120 |
| Walks into a combination | 0 | 21 | 3 |
| Leaves material hanging | 1 | 17 | 3 |
| Lets a pawn promote | 0 | 2 | 3 |
| Allows mate | 0 | 0 | 3 |

- Stockfish's punishing reply was a check 35 times and a capture 138 times.
- **Where the positional blunders started:**

| Stockfish's score before the blunder | Positional blunders |
|---|---|
| Winning, above +2 | 209 |
| Better, +0.5 to +2 | 41 |
| Level | 96 |
| Worse | 99 |

  Their median drop was 2.57 pawns.
- **Piece moved** (sample of every fifth move):

| Piece | All moves | Positional blunders |
|---|---|---|
| Pawn | 16.7% | 21.8% |
| Knight | 9.4% | 12.4% |
| Bishop | 13.7% | 16.0% |
| Rook | 20.1% | 18.9% |
| Queen | 19.7% | 18.4% |
| King | 20.3% | 12.6% |

### 3.8 Results against what the position promised

- **Games where Calvin was +3 or better before one of its moves but did not win: 46.** Of these, 33 were drawn and 13 lost.
- How those 33 draws ended:

| Ending | Draws |
|---|---|
| Fifty-move rule | 15 |
| Threefold repetition | 13 |
| Insufficient material | 4 |
| Other | 1 |

- Games where Calvin was −3 or worse but did not lose: 60.
- Lost games: 163. In 42 of them, Calvin was a pawn or more ahead at some point.

### 3.9 Calvin's own score against Stockfish's

*Calvin's scores here are in its old unit. The table in centipawns is in [`centipawns.md`](centipawns.md).*

This covers 37,843 match moves where both scores were under 1,000 in size.

| | Calvin's score minus Stockfish's, mean | Mean size of the difference |
|---|---|---|
| All | +25 (median +20) | |
| Opening | +11 | 52 |
| Middlegame | +29 | 149 |
| Endgame | +27 | 113 |
| Same number of passed pawns | +22 | |
| **Opponent has more passed pawns** | **+42** | |
| Calvin has more passed pawns | +10 | |

The opponent had a passed pawn on its fifth rank or further, after Calvin's move:

| | Share |
|---|---|
| All moves | 19.5% |
| Positional blunders | 19.6% |

Calvin had such a pawn:

| | Share |
|---|---|
| All moves | 17.8% |
| Positional blunders | 12.6% |

## 4. Findings, ranked by how much they cost

1. **Won positions are not converted.**
   - 46 games from +3 or better were not won, 33 of them drawn, mostly by the fifty-move rule (15) and threefold repetition (13).
   - 209 of the 445 positional blunders gave back much of an advantage of more than 2 pawns.
   - This is the same weakness the learning rounds have measured since round 11: draws by the fifty-move rule from a lead rose from 10 a round to 58.
2. **Middlegame blunders that Calvin does not see.**
   - The middlegame blunder rate, 2.05 per 100 moves, is three to four times that of the opening or endgame.
   - 278 of 498 blunders were unseen by Calvin's own score.
   - Blunders peak at depths 9 to 10, the typical middlegame depth.
3. **Most blunders are not short tactics.**
   - 445 of 498 lose no material within Stockfish's next 10 plies.
   - Hanging material, short combinations, promotions and mates together make up 53.
   - What the network understands matters at least as much as search depth.
4. **The opponent's passed pawns are undervalued.**
   - Calvin's score is about 30 centipawns more optimistic, relative to Stockfish's, when the opponent has more passed pawns than when the numbers are equal or Calvin has more.
   - This bears on PLAN.md section 14, item 17.
5. **Pawn moves are over-represented among positional blunders,** 21.8% against 16.7% of moves. King moves are under-represented, 12.6% against 20.3%.

**Not a concern at 2 min + 1 s:** time pressure. Blunders were rarer late in the clock, because late moves come mostly in simple endings. Games without increment are a separate matter (section 14, item 21).

## 5. Uncertainties and limits

- **Stockfish at 250,000 nodes is strong but not infallible.** Some grades will be wrong, and Stockfish's scores are judgements, not truth.
- **The winning-chances grading counts a fall from +6 to +2 as a blunder,** though the game is still won. Finding 1 depends partly on such moves: they are real for converting wins, but each one costs less than a blunder from a level position.
- **"Positional or long-term" only means no material changed hands within 10 plies** of Stockfish's line. Some are deeper tactics.
- **Calvin's scores are in Kira's own learned units, not Stockfish's.** Only differences between groups of positions, as in finding 4, carry meaning. The overall +25 does not.
- **The phase and passed-pawn tests are simple counting rules** written for this review, not chess judgement.
- **Every match game was at 2 min + 1 s on a fast server.** Other time controls may differ.
- **31 Lichess games are too few** to judge Calvin's openings, or play without increment.
- **The per-game counts in sections 3.3 and 3.8 are grouped by game.** An early version of `summarise.py` merged the two games of each colour-swapped pair, which share a round number. The version here tells them apart by Calvin's colour.

## 6. How to reproduce

1. Install Python 3 and python-chess 2.0.0, and get Stockfish 19 from its official release. Set `CALVIN_SF` to the Stockfish program.
2. Unpack the games: `gunzip -k data/*.gz`.
3. Analyse the moves:

   ```
   python -I scripts/analyse.py moves.jsonl 250000 WORKERS data/match-games.pgn data/lichess-games.pgn
   ```

   Pass several game files if the match games are split. The scripts identify match games by file name and round, so with all match games in one file, colour-swapped pairs share an identifier; `summarise.py` separates them by Calvin's colour. With one thread per Stockfish process and a fixed node count, results should repeat closely but not necessarily to the bit, since Stockfish's search with a fixed node count is mostly, not strictly, repeatable.
4. Summarise and classify:

   ```
   python -I scripts/summarise.py moves.jsonl
   ```

   This writes `blunders.jsonl`. Then:

   ```
   CALVIN_MOVES=moves.jsonl python -I scripts/classify.py blunders.jsonl data/*.pgn
   ```

   This writes `blunders-classified.jsonl`. `features.py` reads `moves-cloud.jsonl` and `blunders-classified.jsonl` from the working folder; rename `moves.jsonl` to match.
5. **The fields of each line of `data/moves.jsonl.gz`:**
   - `game`: identifier;
   - `source`: file name;
   - `lichess`: whether it is a Lichess game;
   - `opp`: the opponent;
   - `colour`: Calvin's colour;
   - `score`: Calvin's result, 1, ½ or 0;
   - `ply`: the move's ply;
   - `move`: the move, in SAN;
   - `fen`: the position before the move;
   - `pieces`: the number of pieces on the board;
   - `before` and `after`: Stockfish's centipawns, from Calvin's side;
   - `calvin`: Calvin's own `score`, `depth` and `secs`, where recorded;
   - `clock`: Calvin's remaining seconds;
   - `tc`: the time control.

   Lines with `"end": true` mark the end of each game.

## 7. Cost

About $0.20 of server time for the main analysis. The blunder classification ran on David's computer and took about a minute.

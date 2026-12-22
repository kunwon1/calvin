# Follow-up analysis and recommendations, 2026-12-21

Claude's own questions on the game review in `README.md`, asked at David's request after he read it. Scripts are in `scripts/` (`own.py`, `scale.py`, `deeper.py`) and outputs in `own-output.txt`, `scale-output.txt` and `deeper-output.txt`.

**Everything under "What it suggests" and "Recommendations" is a proposal, not a decision.**

*Calvin's scores here are in its old unit. The tables in centipawns are in [`centipawns.md`](centipawns.md); the findings stand.*

## Question 1: how do won games slip away?

This covers the 46 games in which Stockfish had Calvin at +3 or better and Calvin did not win (`own.py`, section A).

**Where the advantage peaked:**

| Kind of position at the peak | Games |
|---|---|
| Queens on the board, with other pieces | 32 |
| Rooks and minor pieces | 5 |
| Minor-piece ending | 3 |
| Queen ending | 3 |
| Many pieces, no queens | 3 |

The most common material at the peak was a full middlegame: QRRBN with 4 pawns against QRRBN with 6, in 3 games.

**How it was lost:**
- After the peak, about 3 moves per game each gave back 1.5 pawns or more. In 14 of the 46 games a single move did it.
- The games went on for a median of 70 moves after the peak.
- At the peak, Calvin's own score had a median of +175 in its units, while Stockfish's was +448.

**How the 33 drawn games ended.** Over Calvin's last 20 moves, Stockfish's average score was within 10 centipawns of 0 in 25 of them. These draws were already level when they ended. So the 15 fifty-move and 13 repetition draws are how level endings finish, not Calvin shuffling in a won ending. There are exceptions worth reading move by move:
- the Lichess game Cc5eV7oC, queen against king, lost on time (PLAN.md section 14, item 21);
- one game with queen against knight, Stockfish +1.84 on average;
- one with queen, rook and bishop against queen and rook, Stockfish +0.75 on average.

**What it suggests.** The loss happens in the middlegame, with queens on, before any ending is reached. This is the same weakness as the middlegame blunder rate, seen from the other side. It is not, as the first reading suggested, a lack of endgame technique.

## Question 2: does Calvin know when an ending is won?

These are moves after which Stockfish had Calvin at +3 or better, in match games (`own.py`, section B):

| Kind of position | Moves | Calvin's median score | Share where Calvin says under +1.5 |
|---|---|---|---|
| Queens on, with other pieces | 4,380 | +393 | 7.7% |
| Rooks and minor pieces | 1,785 | +606 | 0.8% |
| Rook ending | 855 | +603 | 0.7% |
| Minor-piece ending | 740 | +614 | 0.9% |
| Pawn ending | 148 | +890 | 1.4% |
| Queen ending | 50 | +1013 | 0.0% |
| Many pieces, no queens | 1,103 | +391 | 3.7% |

**What it suggests.** In real endings, Calvin knows when it is winning about 99% of the time. The doubts come in positions with queens on. Training games started from endgames (PLAN.md section 14, item 11) look less urgent than they did: the learning rounds' endgame checks are about bare king positions, and the review finds no general endgame blindness.

## Question 3: is Calvin's sense of an advantage the same in every phase?

This is Calvin's median score, in its own units, for each band of Stockfish's score after Calvin's move, in match games (`scale.py`):

| Stockfish | Queens on | Queens off, many pieces | Endgame |
|---|---|---|---|
| −30 to −3 pawns | −229 | −182 | −427 |
| −3 to −1.5 | −41 | −85 | −107 |
| −1.5 to −0.5 | −11 | −21 | −70 |
| −0.5 to +0.5 | +24 | +38 | +18 |
| +0.5 to +1.5 | +76 | +95 | +185 |
| +1.5 to +3 | +131 | +143 | +234 |
| +3 to +5 | +192 | +224 | +284 |
| +5 to +10 | +378 | +426 | +614 |
| +10 to +30 | +1018 | (too few) | +1260 |

**What it suggests.**
- For the same advantage by Stockfish's measure, Calvin scores a middlegame position with queens at roughly half to two thirds of what it gives an endgame.
- Its middlegame scale is flattened: good and bad middlegame positions look more alike to Calvin than they are. That fits the middlegame being where it blunders most, and where its advantages slip.

**A likely reason, a hypothesis to test.** Kira learns from the results of its own games, partly faded by distance from the end (decision on fading, rate 0.998 a move), and partly from its own search scores. If Calvin rarely converted middlegame advantages in its training games, its network will have learned that middlegame advantages are worth little. That belief then makes it play as if they are worth little, and the next generation learns from those games. This chain is exactly what decision 46's two lineages can test, and it is one more reason to try a fresh lineage with the deeper search.

## Question 4: would more search have avoided the unseen blunders?

This takes the 269 match-game blunders that Calvin did not see coming, its own score at least 1.5 pawns above Stockfish's. Calvin 0.3.0 was given each position again, at two budgets (`deeper.py`):

| Budget | Depth reached (median) | Plays the blunder again | Plays a move Stockfish rates at least 1.5 pawns better |
|---|---|---|---|
| 2 million nodes, about what it had in the match | 10 | 149 | 69 |
| 16 million nodes, eight times as much | 12 | 146 | 90 |

By phase, eight times the search fixed 3 of 14 opening blunders (21%), 60 of 171 middlegame ones (35%), and 27 of 84 endgame ones (32%).

**What it suggests.**
- Even at the same budget, a fresh search often plays differently from the match. It starts with an empty table and no game history, which accounts for some of the 69.
- Eight times the search, about two plies deeper, fixes only about 21 more blunders. **About two thirds of the unseen blunders remain at eight times the search.**
- So most of Calvin's blunders come from how it judges positions, not from how far it looks. Better networks matter more than more search depth for this kind of mistake.
- Further search steps still help: the 0.3.0 search was worth about 350 Elo, and depth fixes about a third of these blunders. But they will not cure them.

## Recommendations, in order (proposals)

1. **Start the next learning rounds with the two lineages of decision 46, and measure every network that a lineage keeps as broadly as is feasible.** David, 2026-12-21: since the measuring is being built anyway, track as many relevant measures as can reasonably be had, not three. Proposed set, each cheap once the harness task of recommendation 6 exists. The whole set comes from Calvin's own games, Stockfish's verdicts on them (decision 45), and saved positions, and none of it feeds training.
   - **Strength**
     - the self-play SPRT against the previous best, at equal positions and equal time, as now;
     - CCRL-scale rating against the outside engines, with its error bar;
     - score by opponent;
     - Lichess rating and score, once a version has played enough games there.
   - **Accuracy** (Stockfish review of the outside-engine games):
     - blunders, mistakes and inaccuracies per game and per 100 moves, by phase;
     - average centipawn loss by phase, by colour and by opponent;
     - accuracy against the clock;
     - accuracy against Calvin's search depth.
   - **Kinds of blunder:** the share of each type (positional, combination, hanging material, promotion, mate), the share Calvin did not see, the share eight times the search would fix, and the piece moved.
   - **Conversion and defence**
     - games from +3 not won, and how they ended;
     - games from −3 not lost;
     - lost games after being a pawn or more ahead;
     - the moves that gave back 1.5 pawns or more after the peak;
     - the kind of position at the peak.
   - **Judgement** (each new network's scores on a fixed, saved set of positions, against Stockfish's saved scores):
     - the scale table by phase, as in question 3;
     - won-ending recognition by kind of ending, as in question 2;
     - passed-pawn optimism, as in finding 4 of the main review;
     - optimism overall;
     - how well Calvin's score predicts the game's result (calibration).

     The saved set means Stockfish is not needed at play time.
   - **Endgames and draws**
     - the learning rounds' queen and rook against bare king checks, as now;
     - draws by the fifty-move rule, by repetition and by insufficient material, overall and from a lead, in self-play and against outside engines.
   - **Clock:** time losses; time left at the end of a game; time per move by phase; time losses and conversion in games without increment, on Lichess.
   - **Search:** depth reached by phase, nodes per second, how much longer each depth takes than the last, and `bench`.
   - **Training:** loss on positions kept aside; how the targets are spread by phase (recommendation 2); the number of positions and games; decisive results and draws in the round's own games.

   These say whether a network is learning what the review found missing, and show any measure that gets worse while strength goes up. Only the outside-engine matches and the Stockfish review cost server time: about 2 hours and $2 a network at today's sizes (700 games against seven opponents, then 15 minutes of review), an estimate.
2. **Test whether the training targets cause the flattening.** Before changing anything, look at Kira's own training data: how its targets, the faded results mixed with search scores, are spread by phase. If middlegame targets are squeezed towards zero, try a slower fade, or a larger share of search score in the middlegame. Each would be a training setting, chosen and measured like the 0.998 fade was. This stays within principle 1: it changes how Kira learns from its own games, not what it is told about chess.
3. **Keep improving the search, but expect it to cure only part of the blunders.** The next standard steps, each SPRT-gated as before, are worth having for strength. This review says they will fix about a third of the unseen blunders, not most.
4. **Lower the priority of training games that start from endgames** (PLAN.md section 14, item 11), unless the learning rounds' bare-king checks get worse. Calvin recognises won endings; the conversion problem sits earlier.
5. **Fix the no-increment clock problem** (section 14, item 21). It cost a won game on Lichess, and it is cheap to fix.
6. **Make this review a harness task** (section 14, item 16): `levy review` or `cargo xtask review`, run for every release and every network a lineage keeps, so these measures are tracked over time and not rebuilt by hand. Store each review's numbers in `results/` as here.
7. **Read the few true conversion failures move by move:** queen against king lost on time, queen against knight drawn, queen, rook and bishop against queen and rook drawn. They are few, but each may show a specific fault, in search or time management, that the totals cannot.

# The review's scale tables in centipawns, 2026-12-22

When this review was made, Calvin gave its scores in its network's own units. They are now shown in centipawns: 111 units are 100 centipawns, the score from which Calvin wins half of its own games (`results/centipawns-2026-12-22.txt`). These are the tables that compare Calvin's scores with Stockfish's or with a limit in centipawns, worked out again from the same data. Everything else in the review is Stockfish's judgement and does not change.

**The unit was a small part of it.** It explains a tenth of the difference in scale, not most of it: the median at the peak of the games that slipped away is +158, not +175, against Stockfish's +448. The findings stand.

**Calvin's median score for each band of Stockfish's score** (question 3 in `own-analysis.md`)

| Stockfish | Queens on | Queens off, many pieces | Endgame |
|---|---|---|---|
| −30 to −3 pawns | −206 | −164 | −385 |
| −3 to −1.5 | −37 | −77 | −96 |
| −1.5 to −0.5 | −10 | −19 | −63 |
| −0.5 to +0.5 | +22 | +34 | +16 |
| +0.5 to +1.5 | +68 | +86 | +167 |
| +1.5 to +3 | +118 | +129 | +211 |
| +3 to +5 | +173 | +202 | +256 |
| +5 to +10 | +341 | +384 | +553 |
| +10 to +30 | +917 | (too few) | +1135 |

**Moves after which Stockfish had Calvin at +3 or better** (question 2 in `own-analysis.md`)

| Kind of position | Moves | Calvin's median score | Share where Calvin says under +1.5 |
|---|---|---|---|
| Queens on, with other pieces | 4,380 | +354 | 10.0% |
| Rooks and minor pieces | 1,785 | +546 | 1.1% |
| Rook ending | 855 | +543 | 1.1% |
| Minor-piece ending | 740 | +552 | 0.9% |
| Pawn ending | 148 | +802 | 1.4% |
| Queen ending | 50 | +912 | 6.0% |
| Many pieces, no queens | 1,103 | +352 | 4.5% |

**Calvin's score minus Stockfish's** (section 3.9 in `README.md`), over the 38,137 match moves where both were under 1,000

| | Mean | Mean size of the difference |
|---|---|---|
| All | +18 (median +16) | |
| Opening | +8 | 52 |
| Middlegame | +25 | 159 |
| Endgame | +15 | 120 |
| Same number of passed pawns | +14 | |
| **Opponent has more passed pawns** | **+42** | |
| Calvin has more passed pawns | −11 | |

**Blunders Calvin did not see**, its score at least 150 centipawns above Stockfish's (section 3.7 in `README.md`): 265 of 498, where the review has 278. By type: positional or long-term 233, combination 19, hanging material 8, promotion 3, mate 2.

To repeat this, turn `data/moves.jsonl.gz` and `data/blunders.jsonl.gz` into `moves-cloud.jsonl` and `blunders-classified.jsonl` with `scripts/centipawns.py`, then run `scale.py`, `own.py` and `summarise.py` as before. On the scores as they were, the three scripts gave the committed outputs again, line for line.

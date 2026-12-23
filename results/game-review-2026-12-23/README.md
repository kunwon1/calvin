# Game review of Calvin 0.4.0, 2026-12-23

700 games against seven outside engines, with every move of Calvin's judged by Stockfish 19, compared with the same review of 0.3.0 (`results/game-review-2026-12-21/`). It is step B6 of `PLAN.md`. The engine is commit `fb765ea`, whose search is that of 0.4.0 (`bench` 1,415,176), with kira-15, the same network as 0.3.0.

**Stockfish only judges (decision 45).** Nothing it says goes into Calvin, into training or into tuning.

## Strength

About **2750 ± 34 on the scale of the CCRL Blitz list**, where 0.3.0 was 2499 ± 30, worked out by the same program. This is our own estimate, not a CCRL rating, and leaves out the list's own uncertainty of about 20.

| Opponent | CCRL Blitz | 0.4.0 | Won, drawn, lost | 0.3.0 |
|---|---|---|---|---|
| Lynx 0.13.0 | 1630 | 100% | 100, 0, 0 | 99.5% |
| Lynx 0.16.0 | 1972 | 99% | 98, 2, 0 | 94% |
| Blunder 5.0.0 | 2016 | 99% | 98, 2, 0 | 86% |
| Lynx 0.19.0 | 2343 | 84.5% | 75, 19, 6 | 67% |
| Blunder 7.1.0 | 2387 | 90% | 83, 14, 3 | 64% |
| Lynx 1.3.0 | 2652 | 63% | 49, 28, 23 | 36% |
| Blunder 8.0.0 | 2653 | 69.5% | 55, 29, 16 | 37.5% |

- **The two authors' engines disagree more than last time:** 2713 ± 48 from Lynx, 2789 ± 50 from Blunder. The error bars overlap; for 0.3.0 the two were 10 apart.
- **The gain against others is about 250**, against +417 ± 56 over 0.3.0 itself at 30 s + 0.3. Matches against an engine's own earlier version overstate a gain, as expected.
- **Most of what the rating rests on is the four strongest opponents.** The other three lost nearly every game, which says little beyond "much stronger".
- No game was lost on time, by either side. No crash or illegal move.

## Mistakes

| | 0.4.0 | 0.3.0 |
|---|---|---|
| Blunders a game | 0.36 | 0.70 |
| Blunders per 100 moves: opening | 0.39 | 0.69 |
| middlegame | 1.05 | 2.08 |
| endgame | 0.36 | 0.54 |
| Average centipawn loss | 22.9 | 43.5 |
| Median depth, middlegame | 14 | 11 |
| Games from +3 not won | 20 of 578 | 45 of 467 |
| Lost games that were once a pawn ahead | 9 of 48 | 42 of 154 |

| Kind of blunder | 0.4.0 | 0.3.0 |
|---|---|---|
| Positional or long-term | 232 | 435 |
| Leaves material hanging | 12 | 21 |
| Walks into a combination | 4 | 23 |
| Allows mate | 1 | 3 |
| Lets a pawn promote | 0 | 5 |
| **All** | **249** | **487** |
| of which Calvin did not see | 98 (39%) | 256 (53%) |

## What it says

1. **What step B expected has happened.** Combinations, hanging material and unseen blunders all fell. The kinds are small numbers, so 21 to 12 alone would prove little; 23 to 4 and 256 to 98 are clear. The review measures steps A to C2 together, and does not say which of them did it.
2. **What is left is mostly judgement.** 232 of the 249 blunders lose no material within Stockfish's next ten plies, and the middlegame is still where the rate is highest, about three times that of the endgame.
3. **The network's sense of a middlegame advantage is as flat as before,** as it must be, being the same network. Where Stockfish says +3 to +5 with queens on, Calvin's median is +172, and was +173. In endgames it is about +257 both times. That is for step D.
4. **The opponent's passed pawns are still judged too kindly, perhaps less so.** Calvin's score, against Stockfish's, is 17 centipawns more hopeful when the opponent has more passed pawns than when the numbers are equal. It was 30.
5. **Draws from +3 are rarer:** 17, where there were 32. Eight were repetitions and six by the fifty-move rule. That bears on step C15, which is to be taken up only if leads still end that way; the last review found that most such draws were already level when they ended, and that was not looked at again here.

## Limits

- **Part of the fall in blunders may come from winning sooner.** A move is graded by the winning chances it loses, and a won position leaves less to lose. Only the comparison of kinds and of unseen ones is less open to this.
- Stockfish at 250,000 positions a move is strong but not infallible.
- The limits of the first review (its section 5) hold here too.

## How it was run

`results/game-review-tool/`, on an OVH C3-64 (AMD EPYC Milan, 32 processors, Ubuntu 24.04): 2 min + 1 s, Hash 16, 30 games at once, the same openings in the same order as for 0.3.0. 2 hours 42 minutes and about $2.40; the server was deleted at the end.

**A false alarm.** `summary.txt` counts 6 "crashes or illegal moves" against Lynx 0.13.0. All six are fastchess's warnings about faulty lines in Lynx's own analysis, which the first review did not count either; all 100 games ended in checkmate. The job's counter now leaves these warnings out.

| File | What it is |
|---|---|
| `report.txt` | Every measure beside that of 0.3.0 |
| `calvin-0.4.0.json` | The measures, to give to `prepare.sh` as `BEFORE` for the next review |
| `summary.txt`, `bench.txt` | Scores by opponent; speed on the server |
| `data/match-games.pgn.gz` | The 700 games |
| `data/moves.jsonl.gz`, `blunders.jsonl.gz`, `deeper.jsonl.gz` | Stockfish's verdicts, the blunders with their kinds, and Calvin's choices when searching the unseen ones again |

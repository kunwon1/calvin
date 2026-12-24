# Game review of Calvin 0.5.0, 2026-12-23

700 games against seven outside engines, with every move of Calvin's judged by Stockfish 19, compared with the same review of 0.4.0 (`results/game-review-2026-12-23/`). The engine is commit `89a8f26`, whose search and network are those of 0.5.0 (`bench` 1,567,227). The search is that of 0.4.0; the network, the piece values and the scale of the scores are new.

**Stockfish only judges (decision 45).** Nothing it says goes into Calvin, into training or into tuning.

## Strength

About **2950 ± 45 on the scale of the CCRL Blitz list** (2946 as computed), where 0.4.0 was 2750 ± 34, worked out by the same program. This is our own estimate, not a CCRL rating, and leaves out the list's own uncertainty of about 20.

| Opponent | CCRL Blitz | 0.5.0 | Won, drawn, lost | 0.4.0 |
|---|---|---|---|---|
| Lynx 0.13.0 | 1630 | 99.5% | 99, 1, 0 | 100% |
| Lynx 0.16.0 | 1972 | 99.5% | 99, 1, 0 | 99% |
| Blunder 5.0.0 | 2016 | 99% | 98, 2, 0 | 99% |
| Lynx 0.19.0 | 2343 | 96.5% | 93, 7, 0 | 84.5% |
| Blunder 7.1.0 | 2387 | 96.5% | 93, 7, 0 | 90% |
| Lynx 1.3.0 | 2652 | 82.5% | 72, 21, 7 | 63% |
| Blunder 8.0.0 | 2653 | 87.5% | 78, 19, 3 | 69.5% |

- **These opponents are now too weak to measure Calvin well.** The two strongest are about 300 below it, and it lost no game to the other five. The next review needs opponents rated about 2800 to 3200.
- The two authors' engines agree: 2916 ± 65 from Lynx, 2978 ± 62 from Blunder.
- The gain against others is about 195, against +177 ± 37 over 0.4.0 itself at 30 s + 0.3 (`results/kira-17-checks-2026-12-23/`).
- No game was lost on time, by either side. No crash or illegal move.

## Mistakes

| | 0.5.0 | 0.4.0 |
|---|---|---|
| Blunders a game | 0.18 | 0.36 |
| Blunders per 100 moves: opening | 0.20 | 0.39 |
| middlegame | 0.50 | 1.05 |
| endgame | 0.27 | 0.36 |
| Average centipawn loss | 13.2 | 22.9 |
| Median depth, middlegame | 14 | 14 |
| Games from +3 not won | 10 of 642 | 20 of 578 |
| Lost games | 10 | 48 |

129 blunders in all, where there were 249. 122 are positional or long-term, 6 leave material hanging, 1 walks into a combination. Calvin did not see 48 of them (37%).

## What it says

1. **The gain is judgement, not depth.** The search is the same and looks equally deep, and positional blunders fell from 232 to 122. That is what step D was for.
2. **The middlegame is still where it blunders most often,** twice as often as in the endgame, where it was three times.
3. **It no longer judges the opponent's passed pawns too kindly.** Its score, against Stockfish's, was 17 centipawns more hopeful when the opponent had more of them than when the numbers were equal. Now it is 17 less hopeful.
4. **Its sense of a large middlegame advantage is still flat.** Where Stockfish says +3 to +5 with queens on, Calvin's median is +194 in these games (it was +172), but on the saved positions, the same for both, +128 (it was +137). More data did not cure it. That is a question for step D5.
5. **It has become more cautious than Stockfish:** 47 centipawns lower on average in these games, where it was 15. It scored 82% from positions it called level, partly because the opponents are weak.

## Limits

- **Part of the fall in blunders may come from winning sooner.** A move is graded by the winning chances it loses, and a won position leaves less to lose.
- The limits of the earlier reviews hold here too.

## How it was run

`results/game-review-tool/`, as the last stage of the job in `results/kira-17-checks-2026-12-23/`, on an OVH C3-64: 2 min + 1 s, Hash 16, 30 games at once, the same openings in the same order as for 0.4.0. The server was deleted at the end.

The files are the same as in the review of 0.4.0; `calvin-0.5.0.json` is what the next review compares with.

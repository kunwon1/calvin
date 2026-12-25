# Game review of Calvin 0.6.0, 2026-12-25

600 games against six outside engines, with every move of Calvin's judged by Stockfish 19. The engine is commit `7de7dec`, whose search and network are those of 0.6.0 (`bench` 587,437); it still announced itself as 0.5.1. New since 0.5.0: the network kira-19 with its piece values and scale, and the search rules of steps C3 to C5, C8, C9 and C11.

**Stockfish only judges (decision 45).** Nothing it says goes into Calvin, into training or into tuning.

## Strength

About **3235 ± 23 on the scale of the CCRL Blitz list**, where 0.5.0 was 2946 ± 45, worked out by the same program. This is our own estimate, not a CCRL rating, and leaves out the list's own uncertainty of about 20.

| Opponent | CCRL Blitz | 0.6.0 | Won, drawn, lost |
|---|---|---|---|
| Lynx 1.3.0 | 2652 | 95% | 90, 10, 0 |
| Zahak 6.2 | 2825 | 88% | 77, 22, 1 |
| Tcheran 6.0 | 2962 | 82% | 71, 22, 7 |
| Lynx 1.7.0 | 3119 | 65% | 43, 44, 13 |
| Zahak 8.0 | 3161 | 62.5% | 39, 47, 14 |
| Tcheran 7.0 | 3234 | 55% | 25, 60, 15 |

- **The three authors' engines agree:** 3217 ± 48 from Lynx, 3228 ± 38 from Zahak, 3253 ± 35 from Tcheran.
- **Only Lynx 1.3.0 also played 0.5.0,** which scored 82.5% against it. The gain of about 290 therefore rests on the list's scale, not on the same opponents.
- **The opponents fit this time,** but the strongest is level with Calvin. The next review needs some rated 3300 to 3500.
- No game was lost on time, by either side. No crash or illegal move in the games.
- **Lynx 1.5.0 is missing.** Some of its 30 copies started at once never answered, twice; the second time they were given two minutes.

## Mistakes

The opponents are stronger than those of 0.5.0, so these numbers are not like for like, and if anything flatter 0.5.0.

| | 0.6.0 | 0.5.0 |
|---|---|---|
| Blunders a game | 0.19 | 0.18 |
| Blunders per 100 moves: opening | 0.07 | 0.20 |
| middlegame | 0.33 | 0.50 |
| endgame | 0.26 | 0.27 |
| Average centipawn loss | 16.9 | 13.2 |
| Median depth, middlegame | 19 | 14 |
| Games from +3 not won | 10 of 355 | 10 of 642 |
| Lost games | 50 of 600 | 10 of 700 |
| Against Lynx 1.3.0 alone: blunders a game | 0.07 | 0.36 |

115 blunders in all: 104 positional or long-term, 7 leave material hanging, 2 walk into a combination, 2 let a pawn promote. Calvin did not see 50 of them (43%).

## What it says

1. **It looks five ply deeper in the middlegame** at the same time control, though the wider network is slower. Each depth now takes 1.7 times the positions of the last, where it took 2.2.
2. **Middlegame blunders fell by a third** per move, against stronger opponents. The endgame did not improve, and now has more blunders than the middlegame: 60 of the 104 positional ones.
3. **The higher average centipawn loss is not worse play.** Sorted by how the position stood before the move, the average loss is lower than that of 0.5.0 in every group from -3 to +10. The rise comes from having more lost positions, where one step towards mate counts as thousands.
4. **A quarter of the blunders are king moves** (25%, of 22% of all moves), where it was 9%. Worth a look in the endgames.
5. **It agrees with Stockfish better:** the average distance fell from 103 to 81 centipawns in the games, and it is 11 lower than Stockfish on average, where it was 47.
6. **Its sense of a large middlegame advantage is still flat.** Where Stockfish says +3 to +5 with queens on, Calvin's median on the saved positions is +146 (it was +128).

## Limits

- **30 games at once on 32 processors.** The Lynx programs used processor time while Calvin was thinking. Calvin's median depth was 19 or 20 against all six, so it does not seem to have cost Calvin anything.
- The limits of the earlier reviews hold here too.

## How it was run

`results/game-review-tool/` at that commit, on a rented OVH C3-64: 2 min + 1 s, Hash 16, 30 games at once. 2 hours 45 minutes, about $2.50; the server was deleted at the end. During the run fastchess was given two minutes for an engine to start, instead of ten seconds, and Lynx 1.5.0 was put at the end of the list for a second try. The job's exit code was 1, because of Lynx 1.5.0 alone.

The files are the same as in the review of 0.5.0; `calvin-0.6.0.json` is what the next review compares with.

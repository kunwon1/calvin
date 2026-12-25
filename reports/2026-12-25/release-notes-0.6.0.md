Calvin 0.6.0 is about 290 Elo stronger than 0.5.0 by our own estimate: it has a new and larger network, and it looks about five plies deeper in the same time. Calvin is a chess engine written in Rust whose evaluation is learned entirely from games it plays against itself, starting from random numbers. It is written with an AI assistant: the code is written by Claude, an AI model made by Anthropic, under the direction of David Moore.

## What is new

- **A new network, kira-19,** four times as wide as the one in 0.5.0 (256 hidden numbers instead of 64). It learned from 216 million positions, out of 2.56 million games that kira-18, the network between the two, played against itself.
- **Six new search rules,** which save time on moves that are unlikely to matter:
  - passing the turn as a test only when the position is already good enough, and looking less deeply after it;
  - looking less deeply at late moves, by a formula of depth and place;
  - remembering which quiet moves were tried in vain;
  - leaving out hopeless quiet moves near the end of the search;
  - looking a little less far where no earlier search left a best move;
  - leaving out moves that lose material near the end of the search.
- **New piece values,** read out of the new network. The search uses them to judge captures. None are set by hand:

  | | Pawn | Knight | Bishop | Rook | Queen |
  |---|---|---|---|---|---|
  | 0.5.0 | 1.00 | 3.36 | 3.75 | 5.11 | 8.62 |
  | 0.6.0 | 1.00 | 3.31 | 3.66 | 4.87 | 7.70 |

- **The scores shown** are fitted to the new network: 100 centipawns are again an even chance of winning.
- **`EvalFile` reads only networks of the new size.** For an older network, use the Calvin of its time.

## What was measured

**Against engines by other authors**, 600 games at 2 min + 1 s put 0.6.0 at about **3235 ± 25** on the scale of the CCRL Blitz list. This is our own estimate, from games on a rented server, not a CCRL rating. 0.5.0 was put at about 2950 ± 45 in the same way, but against weaker opponents; only Lynx 1.3.0 played both.

| Opponent | CCRL Blitz | 0.6.0 scored | 0.5.0 scored |
|---|---|---|---|
| Lynx 1.3.0 | 2652 | 95% | 82.5% |
| Zahak 6.2 | 2825 | 88% | |
| Tcheran 6.0 | 2962 | 82% | |
| Lynx 1.7.0 | 3119 | 65% | |
| Zahak 8.0 | 3161 | 62.5% | |
| Tcheran 7.0 | 3234 | 55% | |

No game was lost on time, and there was no crash or illegal move.

**Each step against the one before it**, at 8 s + 0.08:

| Match | Games | Elo |
|---|---|---|
| kira-18 vs kira-17 | 1,076 | +43 ± 16 |
| kira-19 vs kira-18 | 522 | +91 ± 23 |
| Passing the turn, refined | 826 | +47 ± 17 |
| Late moves by formula | 1,891 | +21 ± 11 |
| Moves tried in vain | 3,284 | +14 ± 9 |
| Hopeless quiet moves | 860 | +62 ± 16 |
| No remembered move | 2,210 | +23 ± 10 |
| Moves that lose material | 1,796 | +29 ± 11 |
| **The last three together, with kira-19** | 570 | **+100 ± 20** |

The error bars are 95% intervals. The numbers run high, because each match stopped as soon as its result was clear, and they should not be added up. 0.6.0 has not played 0.5.0 itself.

In a review of the 600 games by Stockfish, 0.6.0 made a third fewer blunders for each middlegame move than 0.5.0 did, against stronger opponents. Stockfish only judges Calvin's games; nothing it says goes into Calvin.

The matches are recorded in [`results/`](https://github.com/kunwon1/calvin/tree/v0.6.0/results) and in the [journal](https://github.com/kunwon1/calvin/blob/v0.6.0/docs/journal.md).

**Known weaknesses:**

- **Chess960:** treat it as not working well. Version 0.5.1 lost all of its first eight games against other bots on Lichess. The cause is not known yet, and nothing was changed for it here.
- **Endgames:** it blunders there as often as 0.5.0 did, often with the king.
- **Large advantages** are still underrated while the queens are on the board.
- **Very long games without increment**, over a slow connection: it can still run out of time.

## The programs

| File | For |
|---|---|
| `calvin-v0.6.0-windows-x86-64.zip` | Windows, any 64-bit Intel or AMD processor |
| `calvin-v0.6.0-linux-x86-64.tar.gz` | Linux, the same processors |
| `SHA256SUMS` | Fingerprints of both, to check a download |

Calvin is a UCI engine: add the program to a chess GUI such as Cute Chess or Arena. The network is built in; no other files are needed. `calvin bench` should print 587437 nodes.

Both are built by the release workflow from the commit tagged `v0.6.0` with Rust 1.100.1. Licence: GPL-3.0-or-later.

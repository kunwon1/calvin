Calvin 0.5.0 has a much better sense of who stands better: a new network, which learned from 107 million positions, where the one in 0.4.0 learned from 19 million. Calvin is a chess engine written in Rust whose evaluation is learned entirely from games it plays against itself, starting from random numbers. It is written with an AI assistant: the code is written by Claude, an AI model made by Anthropic, under the direction of David Moore.

## What is new

- **A new network, kira-17,** of the same size and speed as before. It is two steps on from the last one: kira-15 played 320,000 games for kira-16, and kira-16 played 960,000 more for kira-17, which learned from all of them. They are the first training games played since the search was repaired in 0.4.0.
- **New piece values.** The search uses them to judge captures, and reads them out of every new network. None are set by hand:

  | | Pawn | Knight | Bishop | Rook | Queen |
  |---|---|---|---|---|---|
  | 0.4.0 | 1.00 | 3.30 | 3.81 | 5.49 | 10.00 |
  | 0.5.0 | 1.00 | 3.36 | 3.75 | 5.11 | 8.62 |

- **The scores shown** are fitted to the new network: 100 centipawns are again an even chance of winning. They come out about 6% smaller for the same evaluation.

The search is the one of 0.4.0.

## What was measured

| Match | Games | Elo |
|---|---|---|
| **0.5.0 vs 0.4.0, 30 s + 0.3** | 300 | +177 ± 37 |
| kira-16 vs kira-15, 8 s + 0.08 | 314 | +91 ± 33 |
| kira-17 vs kira-16, 8 s + 0.08 | 284 | +106 ± 33 |
| The new piece values vs the old, 8 s + 0.08 | 3,000 | -7 ± 9 |

No game in the first or the last match was lost on time. The error bars are 95% intervals. The two matches of the networks run high, because each stopped as soon as its result was clear. The piece values showed no gain and perhaps a small loss; they are kept because Calvin always takes them from the network it plays with.

**Against engines by other authors**, 700 games at 2 min + 1 s put 0.5.0 at about **2950 ± 45** on the scale of the CCRL Blitz list. The same opponents put 0.4.0 at about 2750 ± 35. This is our own estimate, from games on a rented server, not a CCRL rating. It is also less certain than it looks, because Calvin now stands well above all seven.

| Opponent | CCRL Blitz | 0.5.0 scored | 0.4.0 scored |
|---|---|---|---|
| Lynx 0.13.0 | 1630 | 99.5% | 100% |
| Lynx 0.16.0 | 1972 | 99.5% | 99% |
| Blunder 5.0.0 | 2016 | 99% | 99% |
| Lynx 0.19.0 | 2343 | 96.5% | 84.5% |
| Blunder 7.1.0 | 2387 | 96.5% | 90% |
| Lynx 1.3.0 | 2652 | 82.5% | 63% |
| Blunder 8.0.0 | 2653 | 87.5% | 69.5% |

In a review of those games by Stockfish, 0.5.0 made 0.18 blunders a game, where 0.4.0 made 0.36. Stockfish only judges Calvin's games; nothing it says goes into Calvin.

Every match is recorded in [`results/`](https://github.com/kunwon1/calvin/tree/v0.5.0/results).

**Known weaknesses:** the middlegame is still where it blunders most often, mostly by misjudging a position. It underrates a large advantage while the queens are on the board. In very long games without increment, over a slow connection, it can still run out of time.

## The programs

| File | For |
|---|---|
| `calvin-v0.5.0-windows-x86-64.zip` | Windows, any 64-bit Intel or AMD processor |
| `calvin-v0.5.0-linux-x86-64.tar.gz` | Linux, the same processors |
| `SHA256SUMS` | Fingerprints of both, to check a download |

Calvin is a UCI engine: add the program to a chess GUI such as Cute Chess or Arena. The network is built in; no other files are needed. `calvin bench` should print 1567227 nodes.

Both are built by the release workflow from the commit tagged `v0.5.0` with Rust 1.100.1. Licence: GPL-3.0-or-later.

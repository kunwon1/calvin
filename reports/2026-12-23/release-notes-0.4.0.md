*Draft of 2026-12-23. The gap in [square brackets] waits for the release itself. Not published.*

Calvin 0.4.0 looks much deeper in the same time than 0.3.0, with the same network. Calvin is a chess engine written in Rust whose evaluation is learned entirely from games it plays against itself, starting from random numbers. It is written with an AI assistant: the code is written by Claude, an AI model made by Anthropic, under the direction of David Moore.

## What is new

- **Better choices about captures:**
  - the most promising captures are tried first, judged by playing out the exchange;
  - at the end of a line, every capture that loses nothing is followed, not only recaptures on one square;
  - only captures are generated where only captures are tried.
- **Positions already far ahead are passed over** near the end of the search.
- **The search starts from the last score** and looks near it first (aspiration windows, and principal variation search at the root). Earlier forms of both were rejected before 0.3.0; tried again in matches on the clock, they gain.
- **A passed turn is never answered with another passed turn.**
- **Faster code:** moves take 16 bits, and the search no longer asks for memory while it runs.
- **Scores are shown in centipawns.**

The piece values used to judge captures were read out of Calvin's own network. None were set by hand. The network is the one of 0.3.0.

## What was measured

Against Calvin's own earlier builds, under fastchess with balanced openings, 8 s + 0.08 a move unless stated:

| Match | Games | Elo |
|---|---|---|
| **0.4.0 vs 0.3.0, 30 s + 0.3** | 300 | +417 ± 56 |
| Captures in a better order | 500 | +50 ± 24 |
| Every capture that loses nothing | 408 | +73 ± 29 |
| Search from the last score | 906 | +33 ± 19 |
| Only captures generated | 678 | +37 ± 20 |
| Positions far ahead passed over | 232 | +142 ± 37 |

No game in these matches was lost on time. The error bars are 95% intervals. The figures of the single steps run high, because each match stopped as soon as its result was clear. Gains against an engine's own earlier version also overstate what other opponents would see.

**Against engines by other authors**, 700 games at 2 min + 1 s put 0.4.0 at about **2750 ± 35** on the scale of the CCRL Blitz list. The same opponents put 0.3.0 at about 2500 ± 35. This is our own estimate, from games on a rented server, not a CCRL rating.

| Opponent | CCRL Blitz | 0.4.0 scored | 0.3.0 scored |
|---|---|---|---|
| Lynx 0.13.0 | 1630 | 100% | 99.5% |
| Lynx 0.16.0 | 1972 | 99% | 94% |
| Blunder 5.0.0 | 2016 | 99% | 86% |
| Lynx 0.19.0 | 2343 | 84.5% | 67% |
| Blunder 7.1.0 | 2387 | 90% | 64% |
| Lynx 1.3.0 | 2652 | 63% | 36% |
| Blunder 8.0.0 | 2653 | 69.5% | 37.5% |

In a review of those games by Stockfish, 0.4.0 made 0.36 blunders a game, where 0.3.0 made 0.70. Stockfish only judges Calvin's games; nothing it says goes into Calvin.

Every match is recorded in [`results/`](https://github.com/kunwon1/calvin/tree/v0.4.0/results).

**Known weaknesses:** the middlegame is still where it blunders most often, mostly by misjudging a position. It undervalues the opponent's passed pawns. In very long games without increment, over a slow connection, it can still run out of time.

## The programs

| File | For |
|---|---|
| `calvin-v0.4.0-windows-x86-64.zip` | Windows, any 64-bit Intel or AMD processor |
| `calvin-v0.4.0-linux-x86-64.tar.gz` | Linux, the same processors |
| `SHA256SUMS` | Fingerprints of both, to check a download |

Calvin is a UCI engine: add the program to a chess GUI such as Cute Chess or Arena. The network is built in; no other files are needed. `calvin bench` should print 1415176 nodes.

Both are built by the release workflow from commit [commit] with Rust 1.100.1. Licence: GPL-3.0-or-later.

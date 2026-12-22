> The release notes of Calvin 0.3.0 as published on GitHub, 2026-12-21.

Calvin 0.3.0 adds the first of the standard search techniques to Calvin, a chess engine written in Rust whose evaluation is learned entirely from games it plays against itself, starting from random numbers. It is written with an AI assistant: the code is written by Claude, an AI model made by Anthropic, under the direction of David Moore.

## What is in it

- **A deeper search in the same time.** Five standard techniques, each added on its own and kept only after a match against the build before it showed a gain:
  - asking later moves only whether they beat the first (principal variation search);
  - trying first the quiet moves that recently ended searches (killer moves and history);
  - skipping the full search where passing the turn is already good enough (null move);
  - searching quiet moves late in the order less deeply (late move reductions);
  - looking one move further when in check (check extension).
- **Two time limits per move:** a share of the clock to aim for, after which no new depth starts, and a hard limit. This was tested as safe, not as a gain.
- **The same network as 0.2.0,** kira-15. No piece values or other hand-written chess knowledge went into any of this: move order uses only what the search itself found.

## What was measured

Against Calvin's own earlier builds only, kira-15 on both sides, under fastchess with balanced openings:

| Match | Games | Score | Elo |
|---|---|---|---|
| 0.3.0 vs 0.2.0, 30 s + 0.3 a move | 208 | 85.8% | +313 ± 50 |
| first four techniques vs 0.2.0, 8 s + 0.08 | 214 | 86.0% | +315 ± 61 |
| check extension vs the four, 8 s + 0.08 | 1,602 | 53.1% | +22 ± 15 |
| two time limits vs one, 10 s + 0.1 | 6,000 | 50.7% | +5 ± 7 |
| two time limits vs one, 60 s + 0.6 | 1,200 | 50.6% | +4 ± 15 |

Each technique was also matched against the build before it at 10,000 positions a move, gaining between 13 and 46 Elo. Two other ideas were tried and rejected: aspiration windows and principal variation search at the root lost about 9 Elo each. None of these matches had a game lost on time, an illegal move or a crash.

The error bars are 95% intervals. Gains measured against an engine's own earlier version overstate what other opponents would see; Calvin has not been measured on any rating list. On Lichess, 0.2.0 settled near 2040 in the bot pool ([calvinbot9000](https://lichess.org/@/calvinbot9000)), a different scale from the rating lists. Every match is recorded in [`results/`](https://github.com/kunwon1/calvin/tree/v0.3.0/results).

Known weaknesses: it does not always finish won endgames, and in learning rounds the share of won positions drawn by the fifty-move rule has been growing.

## The programs

| File | For |
|---|---|
| `calvin-v0.3.0-windows-x86-64.zip` | Windows, any 64-bit Intel or AMD processor |
| `calvin-v0.3.0-linux-x86-64.tar.gz` | Linux, the same processors |
| `SHA256SUMS` | Fingerprints of both, to check a download |

Calvin is a UCI engine: add the program to a chess GUI such as Cute Chess or Arena. The network is built in; no other files are needed. `calvin bench` should print 495964 nodes.

Both are built by the release workflow from commit 1bbb027 with Rust 1.100.1. Licence: GPL-3.0-or-later.
